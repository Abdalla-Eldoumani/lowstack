//! `lowstack-server serve`, `backup` and `reset-password`. See the README for how to run it.

use lowstack_server::app::{router, App};
use lowstack_server::auth;
use lowstack_server::db::{name, Db};
use lowstack_server::error::Error;
use lowstack_server::limits::Workers;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const HELP: &str = "\
lowstack-server serve [--data FILE] [--site DIR] [--listen ADDRESS] [--local] [--behind-proxy]
lowstack-server backup [--data FILE] TO
lowstack-server reset-password [--data FILE] EMAIL

  --data FILE      where everything is kept. Without it LOWSTACK_DATA counts, and then lowstack.db
  --site DIR       the exported website, served next to the API
  --listen ADDRESS 127.0.0.1:8080 by default
  --local          let cookies travel without HTTPS, for a test on this machine
  --behind-proxy   take the visitor's address from X-Forwarded-For
";

struct Options {
    data: PathBuf,
    site: Option<PathBuf>,
    listen: SocketAddr,
    local: bool,
    proxy: bool,
    rest: Vec<String>,
}

fn options(args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut o = Options {
        data: std::env::var_os("LOWSTACK_DATA").map_or("lowstack.db".into(), PathBuf::from),
        site: None,
        listen: SocketAddr::from(([127, 0, 0, 1], 8080)),
        local: false,
        proxy: false,
        rest: vec![],
    };
    let mut args = args;
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--data" => o.data = value()?.into(),
            "--site" => o.site = Some(value()?.into()),
            "--listen" => o.listen = value()?.parse().map_err(|e| format!("--listen: {e}"))?,
            "--local" => o.local = true,
            "--behind-proxy" => o.proxy = true,
            _ if a.starts_with("--") => return Err(format!("there is no option {a}")),
            _ => o.rest.push(a),
        }
    }
    Ok(o)
}

async fn app(o: &Options) -> Result<App, Error> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut app = App {
        db: Db::open(Some(&o.data))?,
        workers: Workers::new(cores),
        limiter: Arc::default(),
        nobody: "".into(),
        secure: !o.local,
        proxy: o.proxy,
    };
    app.nobody = auth::seal(&app, name(32)?).await?.into();
    Ok(app)
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let done = match options(args) {
        Err(e) => Err(Error::Bad(e)),
        Ok(o) => match command.as_str() {
            "serve" => serve(o).await,
            "backup" => backup(o),
            "reset-password" => reset(o).await,
            _ => Err(Error::bad(HELP)),
        },
    };
    if let Err(e) = done {
        match e {
            Error::Bad(text) | Error::Broken(text) => eprintln!("{text}"),
            e => eprintln!("{e:?}"),
        }
        std::process::exit(1);
    }
}

async fn serve(o: Options) -> Result<(), Error> {
    if let Some(dir) = o.site.as_ref().filter(|d| !d.join("index.html").exists()) {
        return Err(Error::bad(format!(
            "There is no website in {}. Build it with scripts/build-site.sh",
            dir.display()
        )));
    }
    let app = app(&o).await?;
    let all = router(app, o.site.clone()).into_make_service_with_connect_info::<SocketAddr>();
    let door = tokio::net::TcpListener::bind(o.listen).await.map_err(|e| Error::bad(format!("{}: {e}", o.listen)))?;
    println!("listening on http://{}", o.listen);
    axum::serve(door, all).with_graceful_shutdown(asked_to_stop()).await.map_err(|e| Error::Broken(e.to_string()))
}

/// A new version waits for the requests of the old one to finish.
async fn asked_to_stop() {
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term => {}
    }
}

/// Opening a file that is not there would make a new one, and then the copy of it looks fine and is empty.
fn must_exist(o: &Options) -> Result<(), Error> {
    if o.data.exists() {
        return Ok(());
    }
    Err(Error::bad(format!("There is nothing in {}. Say with --data where the data is.", o.data.display())))
}

/// A copy that is whole, also while the server is writing.
fn backup(o: Options) -> Result<(), Error> {
    let [to] = o.rest.as_slice() else { return Err(Error::bad("backup needs the name of one file to write")) };
    must_exist(&o)?;
    if std::path::Path::new(to).exists() {
        return Err(Error::bad(format!("{to} is there already")));
    }
    Db::open(Some(&o.data))?.now(|c| {
        let mut copy = rusqlite::Connection::open(to)?;
        rusqlite::backup::Backup::new(c, &mut copy)?.run_to_completion(1000, Duration::from_millis(5), None)?;
        Ok(())
    })?;
    println!("wrote {to}");
    Ok(())
}

/// For somebody who has forgotten a password, until the server can send email.
async fn reset(o: Options) -> Result<(), Error> {
    let [email] = o.rest.as_slice() else { return Err(Error::bad("reset-password needs one email address")) };
    must_exist(&o)?;
    let app = app(&o).await?;
    let new = name(16)?;
    let sealed = auth::seal(&app, new.clone()).await?;
    let email = email.clone();
    app.db
        .call(move |c| {
            let t = c.transaction()?;
            if t.execute("UPDATE users SET password = ? WHERE email = ?", rusqlite::params![sealed, email])? == 0 {
                return Err(Error::bad("Nobody has this email."));
            }
            t.execute("DELETE FROM sessions WHERE user = (SELECT id FROM users WHERE email = ?)", [email])?;
            Ok(t.commit()?)
        })
        .await?;
    println!("the password is now {new}");
    Ok(())
}
