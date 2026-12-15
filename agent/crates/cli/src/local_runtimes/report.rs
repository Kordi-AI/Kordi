//! `kordi --list-runtimes`: what this computer can run turns on.

/// The built-in runtime (in builds that have it) and each installed or
/// missing agent CLI, and the runtime the next turn runs on.
pub async fn print_runtimes() {
    let chosen = kordi_core::settings::Settings::load_global()
        .agent_runtime
        .unwrap_or_else(|| super::DEFAULT_AGENT_RUNTIME.to_string());
    println!(
        "Agent runtime: {chosen} (\"agent_runtime\" in {})",
        kordi_core::config::global_settings_path().display()
    );
    if let Ok(Ok((next, notice))) =
        tokio::task::spawn_blocking(|| super::effective_runtime(None)).await
    {
        match next.as_str() {
            super::NO_RUNTIME => println!("Next turn runs on: no runtime"),
            _ => println!("Next turn runs on: {}", super::runtime_label(&next)),
        }
        if let Some(notice) = notice {
            println!("  {notice}");
        }
    }
    if super::BUILT_IN_AVAILABLE {
        println!("  {:18} {:26} built-in", super::BUILT_IN_RUNTIME, "Kordi");
    }
    for runtime in super::discover().await {
        let found = match (&runtime.path, &runtime.version) {
            (Some(path), Some(version)) => format!("{} ({version})", path.display()),
            (Some(path), None) => path.display().to_string(),
            (None, _) => "not installed".into(),
        };
        let sign_in = match runtime.signed_in {
            Some(true) => ", signed in",
            Some(false) => ", not signed in",
            None => "",
        };
        let custom = if runtime.custom_command {
            ", custom command"
        } else {
            ""
        };
        println!(
            "  {:18} {:26} {found}{sign_in}{custom}",
            runtime.id, runtime.label
        );
        for window in
            super::runtime_limits(&runtime.id).map_or_else(Vec::new, |limits| limits.windows)
        {
            let left = 100.0 - window.used_percent;
            if left <= 0.0 {
                println!("  {:18} {:26} {} limit reached", "", "", window.label);
            } else {
                println!("  {:18} {:26} {} {left:.0}% left", "", "", window.label);
            }
        }
    }
}
