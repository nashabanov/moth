use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod macos;

fn main() -> ExitCode {
    #[cfg(target_os = "macos")]
    {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        match args.as_slice() {
            [mode] if mode == "inspect-installation-v1" => return macos::inspect(),
            [mode, user]
                if mode == "install-protected-v1"
                    || mode == "remove-protected-v1"
                    || mode == "service-v1" =>
            {
                let Some(uid) = user.to_str().and_then(|u| u.parse::<u32>().ok()) else {
                    return ExitCode::from(77);
                };
                return if mode == "service-v1" {
                    macos::serve(uid)
                } else {
                    macos::manage(mode == "install-protected-v1", uid)
                };
            }
            [mode] if mode == "single-route-trial" => return macos::trial(None),
            [mode] if mode == "recover-orphaned-single-route-trial" => return macos::orphan(),
            [mode, generation] if mode == "recover-single-route-trial" => {
                if let Some(id) = generation.to_str() {
                    return macos::trial(Some(id));
                }
            }
            _ => {}
        }
    }
    eprintln!("No supported tunnel helper operation was selected.");
    ExitCode::FAILURE
}
