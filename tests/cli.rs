use std::process::Command;

fn shop(args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_shop"))
        .args(args)
        .env_clear()
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn a_command_stops_on_a_missing_variable_and_names_it() {
    for (args, name) in [
        (&["serve"][..], "SHOP_LISTEN_ADDR"),
        (&["migrate"][..], "DATABASE_URL"),
        (&["migrate", "--seed"][..], "DATABASE_URL"),
        (&["pii", "rewrap"][..], "DATABASE_URL"),
    ] {
        let (code, stderr) = shop(args);
        assert_eq!(code, Some(1), "{stderr}");
        assert!(stderr.contains(&format!("{name} is not set")), "{stderr}");
    }
}

#[test]
fn an_unknown_command_prints_usage() {
    for args in [&["seed"][..], &["pii"]] {
        let (code, stderr) = shop(args);
        assert_eq!(code, Some(2));
        assert!(stderr.starts_with("usage:"), "{stderr}");
    }
}
