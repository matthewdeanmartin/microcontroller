use homemail::{accounts::Accounts, store::Store};
use miniframework::desktop::{serve_https, DesktopPlatform, Https};
use std::{env, fs, io, net::TcpListener, path::PathBuf, sync::Arc, thread, time::Duration};

fn setting(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.into())
}
fn main() -> io::Result<()> {
    let dir = PathBuf::from(setting("HOMEMAIL_DATA", ".local"));
    let accounts = Accounts::open(&dir.join("accounts"))?;
    let args: Vec<_> = env::args().skip(1).collect();
    if let [cmd, id, flag] = args.as_slice() {
        if cmd == "add-user" && flag == "--generate" {
            println!("{}", accounts.add_generated(id)?);
            return Ok(());
        }
    }
    if let [cmd, id] = args.as_slice() {
        if cmd == "add-user" {
            return accounts.add(id, &rpassword::prompt_password("Password: ")?);
        }
    }
    if !args.is_empty() {
        return Err(io::Error::other(
            "usage: homemail [add-user address [--generate]]",
        ));
    }
    let store = Store::open(&dir.join("mail.log"))?;
    let https = Https {
        address: setting("HOMEMAIL_HTTPS", "127.0.0.1:8443"),
        cert_pem: fs::read(setting("HOMEMAIL_CERT", "certs/homemail.crt"))?,
        key_pem: fs::read(setting("HOMEMAIL_KEY", "certs/homemail.key"))?,
    };
    let certs =
        rustls_pemfile::certs(&mut https.cert_pem.as_slice()).collect::<Result<Vec<_>, _>>()?;
    let key = rustls_pemfile::private_key(&mut https.key_pem.as_slice())?
        .ok_or(io::ErrorKind::InvalidInput)?;
    let tls = Arc::new(
        rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .map_err(io::Error::other)?,
    );
    let smtp = TcpListener::bind(setting("HOMEMAIL_SMTP", "127.0.0.1:1465"))?;
    let pop = TcpListener::bind(setting("HOMEMAIL_POP3", "127.0.0.1:1995"))?;
    let imap = TcpListener::bind(setting("HOMEMAIL_IMAP", "127.0.0.1:1993"))?;
    let accounts = Arc::new(accounts);
    let store = Arc::new(store);
    let (pool, sender) = homemail::imap::Connections::new();
    let acceptor = pool.clone();
    thread::spawn(move || acceptor.accept(imap, sender));
    for _ in 0..3 {
        let (pool, tls, accounts, store) =
            (pool.clone(), tls.clone(), accounts.clone(), store.clone());
        thread::spawn(move || {
            while let Some(socket) = pool.next() {
                let result = secure_stream(socket, tls.clone(), 2).and_then(|stream| {
                    homemail::imap::pooled_session(stream, &accounts, &store, &pool)
                });
                if let Err(e) = result {
                    eprintln!("IMAP connection ended: {e}")
                }
            }
        });
    }
    let (pop_users, pop_store, pop_tls) = (accounts.clone(), store.clone(), tls.clone());
    thread::spawn(move || {
        for socket in pop.incoming().flatten() {
            if let Err(e) = secure_stream(socket, pop_tls.clone(), 600)
                .and_then(|stream| homemail::pop3::session(stream, &pop_users, &pop_store))
            {
                eprintln!("POP3 connection ended: {e}")
            }
        }
    });
    let (mail_users, mail_store) = (accounts.clone(), store.clone());
    thread::spawn(move || {
        for socket in smtp.incoming().flatten() {
            let result = secure_stream(socket, tls.clone(), 60)
                .and_then(|stream| homemail::smtp::session(stream, &mail_users, &mail_store));
            if let Err(e) = result {
                eprintln!("SMTP connection ended: {e}")
            }
        }
    });
    let site = miniframework::Site::new(
        homemail::web_config(setting("HOMEMAIL_HOST", "localhost")),
        homemail::Web::with_store(Some(accounts), Some(store)),
        DesktopPlatform,
    );
    serve_https(
        &site,
        &setting("HOMEMAIL_HTTP", "127.0.0.1:8080"),
        Some(&https),
        || {},
    )
}

fn secure_stream(
    socket: std::net::TcpStream,
    tls: Arc<rustls::ServerConfig>,
    timeout: u64,
) -> io::Result<rustls::StreamOwned<rustls::ServerConnection, std::net::TcpStream>> {
    socket.set_read_timeout(Some(Duration::from_secs(timeout)))?;
    socket.set_write_timeout(Some(Duration::from_secs(30)))?;
    Ok(rustls::StreamOwned::new(
        rustls::ServerConnection::new(tls).map_err(io::Error::other)?,
        socket,
    ))
}
