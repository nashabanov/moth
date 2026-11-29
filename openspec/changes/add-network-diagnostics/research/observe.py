import importlib.util, contextlib, subprocess, threading, sys, tempfile, http.server
from pathlib import Path
spec=importlib.util.spec_from_file_location("peer","tests/fixtures/profile_peer.py")
peer=importlib.util.module_from_spec(spec)
spec.loader.exec_module(peer)
sys.argv[1:]=[str(Path("target/debug/moth").resolve())]
normal=peer.process
@contextlib.contextmanager
def observe(*args):
    if str(args[-1]).endswith("client.json"):
        import json
        cfg=Path(args[-1])
        doc=json.loads(cfg.read_bytes())
        doc["log"]={"loglevel":"debug"}
        cfg.write_text(json.dumps(doc))
        with tempfile.TemporaryFile() as buf, subprocess.Popen(args,stdin=subprocess.DEVNULL,stdout=buf,stderr=buf) as proc:
            try:
                yield proc
            finally:
                proc.terminate()
                try: proc.wait(2)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
                buf.seek(0)
                data=buf.read().lower()
                print({k:k.encode() in data for k in ["accepted","xhttp is dialing","reality: processed invalid connection","websocket","grpc","httpupgrade","dialing tcp"]})
    else:
        with normal(*args) as proc: yield proc
peer.process=observe
with tempfile.TemporaryDirectory() as d,http.server.ThreadingHTTPServer(("127.0.0.1",0),peer.Origin) as origin:
    threading.Thread(target=origin.serve_forever,daemon=True).start()
    root=Path(d)
    key,cert=peer.certificate(root)
    try:
        for case in [('trojan','raw','reality',None,None),('vless','xhttp','reality','packet-up',None),('trojan','ws','tls',None,None),('trojan','grpc','tls',None,None),('vless','httpupgrade','tls',None,None)]:
            print(case,flush=True)
            peer.roundtrip(*case,root,origin.server_port,key,cert)
            print("forwarded and released",flush=True)
    finally: origin.shutdown()
