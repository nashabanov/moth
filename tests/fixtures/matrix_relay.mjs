// Loopback-only peer observer for the installed-engine matrix. Record only
// selected transport metadata, never raw headers, credentials or payloads.
import fs from 'node:fs';
import net from 'node:net';
import tls from 'node:tls';
import http2 from 'node:http2';

const [kind, listen, upstream, key, cert, evidence] = process.argv.slice(2);
const options = {key: fs.readFileSync(key), cert: fs.readFileSync(cert)};
const record = value => fs.appendFileSync(evidence, JSON.stringify(value) + '\n');
function forward(client) {
    const peer = net.connect(Number(upstream), '127.0.0.1');
    client.on('error', () => peer.destroy());
    peer.on('error', () => client.destroy());
    client.on('close', () => peer.destroy());
    peer.on('close', () => client.destroy());
    if (kind === 'fingerprint') {
        let hello = Buffer.alloc(0);
        function observeHello(chunk) {
            hello = Buffer.concat([hello, chunk.subarray(0, 512)]);
            if (hello.length < 44) return;
            const cipherOffset = 44 + hello[43];
            if (hello.length < cipherOffset + 2) return;
            peer.off('data', observeHello);
            if (hello[0] === 22 && hello[5] === 2) {
                record({cipher: hello.readUInt16BE(cipherOffset)});
            }
        }
        peer.on('data', observeHello);
        client.pipe(peer).pipe(client);
        return;
    }
    let header = '';
    const observe = chunk => {
        header += chunk.toString('latin1', 0, 8192);
        if (!header.includes('\r\n\r\n') && header.length < 8192) return;
        client.off('data', observe);
        const [first, ...fields] = header.split('\r\n\r\n', 1)[0].split('\r\n');
        record({method: first.split(' ')[0], path: first.split(' ')[1]?.split('?')[0],
            host: fields.some(s => /^host: localhost$/i.test(s)),
            early: fields.some(s => /^sec-websocket-protocol: [\w+/_=-]+$/i.test(s)),
            marker: fields.includes('X-Matrix: fixture') || fields.includes('x-matrix: fixture')});
        header = '';
    };
    client.on('data', observe);
    client.pipe(peer).pipe(client);
}
const server = kind === 'grpc' ? http2.createSecureServer(options) :
    kind === 'fingerprint' ? net.createServer(forward) :
    tls.createServer({...options, ALPNProtocols: ['http/1.1']}, forward);
if (kind === 'grpc') {
    server.on('stream', (stream, headers) => {
        // This negative control terminates at a known HTTP/2 peer.
        stream.on('error', () => {});
        record({authority: headers[':authority'], path: headers[':path']});
        stream.respond({':status': 200, 'content-type': 'application/grpc', 'grpc-status': '7'});
        stream.end();
    });
}
server.on('tlsClientError', () => {});
server.listen(Number(listen), '127.0.0.1');
