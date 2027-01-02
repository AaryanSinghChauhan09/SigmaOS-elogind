#![forbid(unsafe_code)]

//! sigmaos-elogind — loginctl-style CLI for the elogind manager.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};
use serde_json::json;
use sigmaos_elogind_lib::{DeviceKind, Elogind, SysRunner};

fn main() -> ExitCode {
    let cli = Command::new("sigmaos-elogind")
        .version(env!("CARGO_PKG_VERSION"))
        .about("elogind-compatible login/session manager (loginctl subset)")
        .arg(
            Arg::new("state-dir")
                .long("state-dir")
                .value_name("DIR")
                .env("SIGMAOS_ELOGIND_STATE")
                .default_value("/var/lib/elogind")
                .help("State directory"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .global(true)
                .help("JSON output"),
        )
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(Command::new("list-users").about("List users"))
        .subcommand(
            Command::new("list-sessions").about("List sessions").arg(
                Arg::new("all")
                    .long("all")
                    .action(ArgAction::SetTrue)
                    .help("Include closed"),
            ),
        )
        .subcommand(Command::new("list-seats").about("List seats"))
        .subcommand(Command::new("list-devices").about("List devices"))
        .subcommand(
            Command::new("user-status")
                .about("Show user status")
                .arg(Arg::new("user").required(true)),
        )
        .subcommand(
            Command::new("session-status")
                .about("Show session status")
                .arg(
                    Arg::new("id")
                        .required(true)
                        .value_parser(clap::value_parser!(u64)),
                ),
        )
        .subcommand(
            Command::new("create-user")
                .about("Create a user")
                .arg(Arg::new("name").required(true))
                .arg(
                    Arg::new("uid")
                        .long("uid")
                        .value_parser(clap::value_parser!(u32)),
                ),
        )
        .subcommand(
            Command::new("delete-user")
                .about("Delete a user")
                .arg(Arg::new("name").required(true))
                .arg(Arg::new("force").long("force").action(ArgAction::SetTrue)),
        )
        .subcommand(
            Command::new("linger")
                .about("Get/set linger")
                .arg(Arg::new("name").required(true))
                .arg(Arg::new("on").long("on").action(ArgAction::SetTrue))
                .arg(Arg::new("off").long("off").action(ArgAction::SetTrue)),
        )
        .subcommand(
            Command::new("open-session")
                .about("Open a session")
                .arg(Arg::new("user").required(true))
                .arg(Arg::new("seat").required(true))
                .arg(Arg::new("cmd").num_args(0..).help("Command to spawn"))
                .arg(Arg::new("kind").long("kind").default_value("unspec")),
        )
        .subcommand(
            Command::new("close-session").about("Close a session").arg(
                Arg::new("id")
                    .required(true)
                    .value_parser(clap::value_parser!(u64)),
            ),
        )
        .subcommand(
            Command::new("terminate-session")
                .about("Terminate a session")
                .arg(
                    Arg::new("id")
                        .required(true)
                        .value_parser(clap::value_parser!(u64)),
                ),
        )
        .subcommand(
            Command::new("terminate-user")
                .about("Terminate all user sessions")
                .arg(Arg::new("name").required(true)),
        )
        .subcommand(
            Command::new("create-seat")
                .about("Create a seat")
                .arg(Arg::new("name").required(true))
                .arg(
                    Arg::new("vt")
                        .long("vt")
                        .value_parser(clap::value_parser!(u32)),
                ),
        )
        .subcommand(
            Command::new("activate")
                .about("Activate a seat's VT")
                .arg(Arg::new("seat").required(true)),
        )
        .subcommand(
            Command::new("attach-device")
                .about("Attach device to seat")
                .arg(Arg::new("path").required(true))
                .arg(
                    Arg::new("kind")
                        .required(true)
                        .value_parser(["drm", "input", "video", "other"]),
                )
                .arg(Arg::new("seat").required(true)),
        )
        .subcommand(
            Command::new("detach-device")
                .about("Detach device")
                .arg(Arg::new("path").required(true)),
        )
        .subcommand(Command::new("reap").about("Reap dead sessions"))
        .subcommand(Command::new("status").about("Overall status"));

    let m = cli.get_matches();
    let dir = PathBuf::from(m.get_one::<String>("state-dir").unwrap());
    let json = m.get_flag("json");
    let mgr = Elogind::new(dir, SysRunner);

    let result = match m.subcommand() {
        Some(("list-users", _)) => cmd_list_users(&mgr, json),
        Some(("list-sessions", a)) => cmd_list_sessions(&mgr, json, a.get_flag("all")),
        Some(("list-seats", _)) => cmd_list_seats(&mgr, json),
        Some(("list-devices", _)) => cmd_list_devices(&mgr, json),
        Some(("user-status", a)) => {
            cmd_user_status(&mgr, json, a.get_one::<String>("user").unwrap())
        }
        Some(("session-status", a)) => {
            cmd_session_status(&mgr, json, *a.get_one::<u64>("id").unwrap())
        }
        Some(("create-user", a)) => cmd_create_user(&mgr, json, a),
        Some(("delete-user", a)) => cmd_delete_user(&mgr, json, a),
        Some(("linger", a)) => cmd_linger(&mgr, json, a),
        Some(("open-session", a)) => cmd_open_session(&mgr, json, a),
        Some(("close-session", a)) => {
            cmd_close_session(&mgr, json, *a.get_one::<u64>("id").unwrap())
        }
        Some(("terminate-session", a)) => {
            cmd_terminate_session(&mgr, json, *a.get_one::<u64>("id").unwrap())
        }
        Some(("terminate-user", a)) => {
            cmd_terminate_user(&mgr, json, a.get_one::<String>("name").unwrap())
        }
        Some(("create-seat", a)) => cmd_create_seat(&mgr, json, a),
        Some(("activate", a)) => cmd_activate(&mgr, json, a.get_one::<String>("seat").unwrap()),
        Some(("attach-device", a)) => cmd_attach(&mgr, json, a),
        Some(("detach-device", a)) => cmd_detach(&mgr, json, a.get_one::<String>("path").unwrap()),
        Some(("reap", _)) => cmd_reap(&mgr, json),
        Some(("status", _)) => cmd_status(&mgr, json),
        _ => unreachable!(),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-elogind: {e}");
            ExitCode::from(1)
        }
    }
}

// ---- output helpers ----

fn out(json_mode: bool, text: String, val: serde_json::Value) -> Result<(), String> {
    if json_mode {
        println!("{}", serde_json::to_string_pretty(&val).unwrap());
    } else {
        print!("{}", text);
    }
    Ok(())
}

fn map_err(e: sigmaos_elogind_lib::ManagerError) -> String {
    e.to_string()
}

// ---- commands ----

fn cmd_list_users(mgr: &Elogind<SysRunner>, json: bool) -> Result<(), String> {
    let users = mgr.users().map_err(map_err)?;
    if json {
        return out(true, String::new(), json!({"users": users}));
    }
    for u in users {
        println!(
            "{} uid={} linger={}{}",
            u.name,
            u.uid,
            u.linger,
            if u.locked { " locked" } else { "" }
        );
    }
    Ok(())
}

fn cmd_list_sessions(mgr: &Elogind<SysRunner>, json: bool, all: bool) -> Result<(), String> {
    let s = mgr.sessions(!all).map_err(map_err)?;
    if json {
        return out(true, String::new(), json!({"sessions": s}));
    }
    for x in s {
        println!(
            "#{} user={} seat={} vt={:?} pid={} state={:?} cmd={}",
            x.id, x.user, x.seat, x.vt, x.leader_pid, x.state, x.command
        );
    }
    Ok(())
}

fn cmd_list_seats(mgr: &Elogind<SysRunner>, json: bool) -> Result<(), String> {
    let s = mgr.seats().map_err(map_err)?;
    if json {
        return out(true, String::new(), json!({"seats": s}));
    }
    for x in s {
        println!(
            "{} vt={:?} devices={} state={:?}",
            x.name,
            x.vt,
            x.devices.len(),
            x.state
        );
    }
    Ok(())
}

fn cmd_list_devices(mgr: &Elogind<SysRunner>, json: bool) -> Result<(), String> {
    let d = mgr.devices().map_err(map_err)?;
    if json {
        return out(true, String::new(), json!({"devices": d}));
    }
    for x in d {
        println!(
            "{} kind={:?} seat={} uaccess={}",
            x.path, x.kind, x.seat, x.uaccess
        );
    }
    Ok(())
}

fn cmd_user_status(mgr: &Elogind<SysRunner>, json: bool, name: &str) -> Result<(), String> {
    let u = mgr.user(name).map_err(map_err)?;
    let sessions = mgr.user_sessions(name).map_err(map_err)?;
    if json {
        return out(
            true,
            String::new(),
            json!({"user": u, "sessions": sessions}),
        );
    }
    println!("User {} uid={} linger={}", u.name, u.uid, u.linger);
    println!("  Sessions: {}", sessions.len());
    for s in sessions {
        println!(
            "    #{} {} vt={:?} pid={}",
            s.id, s.command, s.vt, s.leader_pid
        );
    }
    Ok(())
}

fn cmd_session_status(mgr: &Elogind<SysRunner>, json: bool, id: u64) -> Result<(), String> {
    let s = mgr
        .sessions(false)
        .map_err(map_err)?
        .into_iter()
        .find(|x| x.id == id)
        .ok_or_else(|| format!("session not found: {id}"))?;
    if json {
        return out(true, String::new(), json!({"session": s}));
    }
    println!(
        "Session #{id} user={} seat={} vt={:?} pid={} state={:?}\n  cmd: {}",
        s.user, s.seat, s.vt, s.leader_pid, s.state, s.command
    );
    Ok(())
}

fn cmd_create_user(
    mgr: &Elogind<SysRunner>,
    json: bool,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let name = a.get_one::<String>("name").unwrap();
    let uid = a.get_one::<u32>("uid").copied();
    let u = mgr.create_user(name, uid).map_err(map_err)?;
    out(
        json,
        format!("created user {} uid={}\n", u.name, u.uid),
        json!({"user": u}),
    )
}

fn cmd_delete_user(
    mgr: &Elogind<SysRunner>,
    json: bool,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let name = a.get_one::<String>("name").unwrap();
    mgr.delete_user(name, a.get_flag("force"))
        .map_err(map_err)?;
    out(
        json,
        format!("deleted user {}\n", name),
        json!({"deleted": name}),
    )
}

fn cmd_linger(mgr: &Elogind<SysRunner>, json: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let name = a.get_one::<String>("name").unwrap();
    if a.get_flag("on") {
        mgr.set_linger(name, true).map_err(map_err)?;
    } else if a.get_flag("off") {
        mgr.set_linger(name, false).map_err(map_err)?;
    }
    let on = mgr.linger(name).map_err(map_err)?;
    out(
        json,
        format!("{} linger={}\n", name, on),
        json!({"user": name, "linger": on}),
    )
}

fn cmd_open_session(
    mgr: &Elogind<SysRunner>,
    json: bool,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let user = a.get_one::<String>("user").unwrap();
    let seat = a.get_one::<String>("seat").unwrap();
    let kind = a.get_one::<String>("kind").unwrap();
    let argv: Vec<String> = a
        .get_many::<String>("cmd")
        .map(|v| v.cloned().collect())
        .unwrap_or_default();
    let s = mgr
        .open_session(
            user,
            seat,
            if argv.is_empty() { None } else { Some(&argv) },
            kind,
        )
        .map_err(map_err)?;
    out(
        json,
        format!("session #{} opened for {} on {}\n", s.id, s.user, s.seat),
        json!({"session": s}),
    )
}

fn cmd_close_session(mgr: &Elogind<SysRunner>, json: bool, id: u64) -> Result<(), String> {
    let s = mgr.close_session(id).map_err(map_err)?;
    out(
        json,
        format!("session #{} closed\n", id),
        json!({"session": s}),
    )
}

fn cmd_terminate_session(mgr: &Elogind<SysRunner>, json: bool, id: u64) -> Result<(), String> {
    let s = mgr.terminate_session(id).map_err(map_err)?;
    out(
        json,
        format!("session #{} terminating\n", id),
        json!({"session": s}),
    )
}

fn cmd_terminate_user(mgr: &Elogind<SysRunner>, json: bool, name: &str) -> Result<(), String> {
    let ids = mgr.terminate_user(name).map_err(map_err)?;
    out(
        json,
        format!("terminated {} sessions for {}\n", ids.len(), name),
        json!({"user": name, "terminated": ids}),
    )
}

fn cmd_create_seat(
    mgr: &Elogind<SysRunner>,
    json: bool,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let name = a.get_one::<String>("name").unwrap();
    let vt = a.get_one::<u32>("vt").copied();
    let s = mgr.create_seat(name, vt).map_err(map_err)?;
    out(
        json,
        format!("seat {} created\n", s.name),
        json!({"seat": s}),
    )
}

fn cmd_activate(mgr: &Elogind<SysRunner>, json: bool, seat: &str) -> Result<(), String> {
    mgr.activate_seat(seat).map_err(map_err)?;
    out(
        json,
        format!("activated {}\n", seat),
        json!({"activated": seat}),
    )
}

fn cmd_attach(mgr: &Elogind<SysRunner>, json: bool, a: &clap::ArgMatches) -> Result<(), String> {
    let path = a.get_one::<String>("path").unwrap();
    let kind = DeviceKind::parse(a.get_one::<String>("kind").unwrap()).unwrap();
    let seat = a.get_one::<String>("seat").unwrap();
    let d = mgr.attach_device(path, kind, seat).map_err(map_err)?;
    out(
        json,
        format!("attached {} to {}\n", d.path, d.seat),
        json!({"device": d}),
    )
}

fn cmd_detach(mgr: &Elogind<SysRunner>, json: bool, path: &str) -> Result<(), String> {
    mgr.detach_device(path).map_err(map_err)?;
    out(
        json,
        format!("detached {}\n", path),
        json!({"detached": path}),
    )
}

fn cmd_reap(mgr: &Elogind<SysRunner>, json: bool) -> Result<(), String> {
    let ids = mgr.reap().map_err(map_err)?;
    out(
        json,
        format!("reaped {} sessions\n", ids.len()),
        json!({"reaped": ids}),
    )
}

fn cmd_status(mgr: &Elogind<SysRunner>, json: bool) -> Result<(), String> {
    let users = mgr.users().map_err(map_err)?.len();
    let sessions = mgr.sessions(false).map_err(map_err)?.len();
    let seats = mgr.seats().map_err(map_err)?.len();
    let devices = mgr.devices().map_err(map_err)?.len();
    out(
        json,
        format!(
            "users={} sessions={} seats={} devices={}\n",
            users, sessions, seats, devices
        ),
        json!({"users": users, "sessions": sessions, "seats": seats, "devices": devices}),
    )
}
