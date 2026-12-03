//! Disposable packages, pointer activation, integrity failures and concurrent installation attempts.
use super::*;
use crate::release::{fixture_release, verify_stream};
use std::io::Cursor;

const SOURCE: &str = "fedcba9876543210fedcba9876543210fedcba98";
fn files(p: Platform) -> Vec<(String, Vec<u8>)> {
    let id = if p == Platform::Linux {
        "fedcba98"
    } else {
        "0.5.1"
    };
    let mut result = vec![
        (
            "VERSION".into(),
            format!("version {id}\nsource {SOURCE}\n").into_bytes(),
        ),
        (
            format!("bin/{}", p.exe()),
            b"verified fixture executable".to_vec(),
        ),
        ("assets/registry.json".into(), b"{}".to_vec()),
    ];
    let prefix = if p == Platform::Linux { "./" } else { "" };
    let manifest = result
        .iter()
        .map(|(n, b)| format!("{:x}  {prefix}{n}\n", Sha256::digest(b)))
        .collect::<String>();
    result.push((
        if p == Platform::Linux {
            "SHA256SUMS"
        } else {
            "SHA256SUMS.txt"
        }
        .into(),
        manifest.into_bytes(),
    ));
    result
}
fn fixture(p: Platform, extra: Option<(&str, &[u8])>) -> Vec<u8> {
    let mut entries = files(p);
    if let Some((n, d)) = extra {
        entries.push((n.into(), d.into()));
    }
    if p == Platform::Linux {
        let gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gzip);
        for (n, b) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_size(b.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(
                &mut h,
                format!("tbg-origins-linux-beta-fedcba98/{n}"),
                b.as_slice(),
            )
            .unwrap();
        }
        return tar.into_inner().unwrap().finish().unwrap();
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (n, b) in entries {
        zip.start_file(
            format!("tbg-origins-0.5.1-windows-x86_64/{n}"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(&b).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
fn seed(root: &Path, p: Platform) -> Installation {
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::create_dir(root.join("assets")).unwrap();
    fs::write(root.join("RELEASE"), "0.5.0\n").unwrap();
    fs::write(root.join("VERSION"), "version 0.5.0\n").unwrap();
    fs::write(root.join("assets/registry.json"), "{}").unwrap();
    let exe = root.join("bin").join(p.exe());
    fs::write(&exe, b"old").unwrap();
    Installation::from_exe(&exe, p).unwrap()
}
fn stage(i: &Installation, p: Platform, data: &[u8]) -> Result<Prepared> {
    let r = fixture_release(p, "0.5.1".parse().unwrap(), data);
    i.stage(&r, |w| {
        verify_stream(&mut &*data, w, r.size, &r.digest, |_| {})
    })
}
#[test]
fn portable_windows_activation_preserves_seed_and_reverts_on_failed_launch() {
    let tmp = tempfile::tempdir().unwrap();
    let i = seed(tmp.path(), Platform::Windows);
    let bytes = fixture(Platform::Windows, None);
    fs::write(tmp.path().join("notes.txt"), "personal").unwrap();
    let first = stage(&i, Platform::Windows, &bytes).unwrap();
    assert!(matches!(
        stage(&i, Platform::Windows, &bytes),
        Err(Error::Busy)
    ));
    assert!(matches!(
        first.activate(|_, _| Err(Error::Storage)),
        Err(Error::Storage)
    ));
    assert_eq!(i.active().unwrap(), i.base);
    drop(
        stage(&i, Platform::Windows, &bytes)
            .unwrap()
            .activate(|exe, dir| {
                assert_eq!(fs::read(exe)?, b"verified fixture executable");
                assert_eq!(package_version(dir)?, "0.5.1".parse()?);
                Ok(())
            })
            .unwrap(),
    );
    assert_ne!(i.active().unwrap(), i.base);
    assert!(matches!(
        stage(&i, Platform::Windows, &bytes),
        Err(Error::Changed)
    ));
    assert_eq!(fs::read(tmp.path().join("notes.txt")).unwrap(), b"personal");
    assert_eq!(
        fs::read(tmp.path().join("bin").join(i.platform.exe())).unwrap(),
        b"old"
    );
}
#[test]
#[cfg(unix)]
fn linux_current_switch_is_atomic_and_old_unmodified_files_alone_are_retired() {
    let t = tempfile::tempdir().unwrap();
    let b = t.path().canonicalize().unwrap();
    let root = b.join("versions/01234567");
    std::os::unix::fs::symlink(&root, b.join("current")).unwrap();
    let i = seed(&root, Platform::Linux);
    let digest = format!("{:x}", Sha256::digest(b"old"));
    fs::write(
        root.join("SHA256SUMS"),
        format!("{digest}  ./bin/tbg-world-client\n"),
    )
    .unwrap();
    fs::write(root.join("notes.txt"), "keep").unwrap();
    let data = fixture(Platform::Linux, None);
    let first = stage(&i, Platform::Linux, &data).unwrap();
    assert!(first.activate(|_, _| Err(Error::Storage)).is_err());
    assert_eq!(i.active().unwrap(), root);
    drop(
        stage(&i, Platform::Linux, &data)
            .unwrap()
            .activate(|_, _| Ok(()))
            .unwrap(),
    );
    assert_eq!(i.active().unwrap(), b.join("versions/fedcba98"));
    retire(&root, Platform::Linux).unwrap();
    assert!(!root.join("bin/tbg-world-client").exists());
    assert_eq!(fs::read(root.join("notes.txt")).unwrap(), b"keep");
}
#[test]
fn rejected_downloads_and_modified_stage_never_run_or_change_the_pointer() {
    let t = tempfile::tempdir().unwrap();
    let i = seed(t.path(), Platform::Windows);
    let data = fixture(Platform::Windows, None);
    let release = fixture_release(Platform::Windows, "0.5.1".parse().unwrap(), &data);
    let mut altered = data.clone();
    altered[0] ^= 1;
    for bad in [
        &data[..data.len() - 2],
        altered.as_slice(),
        b"corrupt".as_slice(),
    ] {
        assert!(
            i.stage(&release, |w| verify_stream(
                &mut &*bad,
                w,
                release.size,
                &release.digest,
                |_| {}
            ))
            .is_err()
        );
    }
    let p = stage(&i, Platform::Windows, &data).unwrap();
    fs::write(
        p.staging.path().join("payload/bin/tbg-world-client.exe"),
        b"altered",
    )
    .unwrap();
    assert!(
        p.activate(|_, _| panic!("unverified executable launched"))
            .is_err()
    );
    assert_eq!(i.active().unwrap(), i.dir);
}
#[test]
fn archives_reject_traversal_devices_aliases_and_a_package_for_the_wrong_os() {
    let t = tempfile::tempdir().unwrap();
    let i = seed(t.path(), Platform::Windows);
    for name in [
        "../outside",
        "assets/../../outside",
        "assets/CON.png",
        "bin/TBG-WORLD-CLIENT.exe",
        "assets/escape:stream",
        "assets/file.",
    ] {
        assert!(
            stage(
                &i,
                Platform::Windows,
                &fixture(Platform::Windows, Some((name, b"data")))
            )
            .is_err(),
            "{name}"
        );
    }
    assert!(stage(&i, Platform::Windows, &fixture(Platform::Linux, None)).is_err());
    assert!(!t.path().join("outside").exists());
}

#[test]
fn official_metadata_and_checksum_bind_the_local_http_download_to_the_selected_archive() {
    use crate::release::read_channel;
    use std::{io::BufRead, net::TcpListener};
    let data = fixture(Platform::Windows, None);
    let name = "tbg-origins-0.5.1-windows-x86_64.zip";
    let hash = format!("{:x}", Sha256::digest(&data));
    let sum = format!("{hash}  {name}\n");
    let origin = "https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/download/origins-v0.5.1";
    let meta = serde_json::json!([{"tag_name":"origins-v0.5.1","draft":false,"prerelease":false,"assets":[
        {"name":name,"size":data.len(),"digest":format!("sha256:{hash}"),"state":"uploaded","browser_download_url":format!("{origin}/{name}")},
        {"name":format!("{name}.sha256"),"size":sum.len(),"digest":null,"state":"uploaded","browser_download_url":format!("{origin}/{name}.sha256")}]}]);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let svc = std::thread::spawn(move || {
        for bytes in [meta.to_string().into_bytes(), sum.into_bytes(), data] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = std::io::BufReader::new(&mut stream);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            )
            .unwrap();
            stream.write_all(&bytes).unwrap();
        }
    });
    let get = |url: &str, _: &str| {
        let uri = url.parse::<ureq::http::Uri>().unwrap();
        ureq::get(format!("http://{addr}{}", uri.path()))
            .call()
            .map_err(|_| Error::Offline)
    };
    let release = read_channel(Platform::Windows, get).unwrap();
    let t = tempfile::tempdir().unwrap();
    let i = seed(t.path(), Platform::Windows);
    let staged = i
        .stage(&release, |out| {
            let mut response = get(&format!("{origin}/{name}"), "")?;
            verify_stream(
                &mut response.body_mut().as_reader(),
                out,
                release.size,
                &release.digest,
                |_| {},
            )
        })
        .unwrap();
    drop(
        staged
            .activate(|exe, _| {
                assert_eq!(fs::read(exe)?, b"verified fixture executable");
                Ok(())
            })
            .unwrap(),
    );
    svc.join().unwrap();
}

#[test]
fn native_process_readiness_distinguishes_a_crash_from_a_verified_start() {
    use std::time::Duration;
    let temp = tempfile::tempdir().unwrap();
    let ack = temp.path().join("receipt");
    let id = "e".repeat(64);
    let mut failed = Command::new(env::current_exe().unwrap())
        .arg("--list")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    assert!(!restart::started(
        &mut failed,
        &ack,
        &id,
        true,
        Duration::from_secs(4)
    ));
    fs::write(&ack, &id).unwrap();
    let mut ready = Command::new(env::current_exe().unwrap())
        .arg("--list")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    assert!(restart::started(
        &mut ready,
        &ack,
        &id,
        true,
        Duration::from_secs(4)
    ));
    ready.wait().unwrap();
}

#[test]
fn candidate_accepts_the_matching_stable_release_once() {
    let tmp = tempfile::tempdir().unwrap();
    let stable = seed(tmp.path(), Platform::Linux);
    let version = stable.version;
    assert!(!stable.accepts(version));
    fs::write(
        tmp.path().join("VERSION"),
        "version abc1234\nchannel candidate\n",
    )
    .unwrap();
    let candidate =
        Installation::from_exe(&tmp.path().join("bin/tbg-world-client"), Platform::Linux).unwrap();
    assert!(candidate.accepts(version));
    assert!(!candidate.accepts("0.4.1".parse().unwrap()));
}
