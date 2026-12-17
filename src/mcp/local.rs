//! Windows stdio bridge. A fresh secret lives in the user's local app data
//! only while sharing. Prove both endpoints know it before sending any JSON.
use async_io::Async;
use futures_lite::{AsyncReadExt, AsyncWriteExt};
use ring::hmac;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    time::Duration,
};
use subtle::ConstantTimeEq;
use uuid::Uuid;

type Key = [u8; 32];
fn proof(key: &Key, role: u8, a: &[u8], b: &[u8]) -> hmac::Tag {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    let mut mac = hmac::Context::with_key(&key);
    mac.update(&[role]);
    mac.update(a);
    mac.update(b);
    mac.sign()
}

pub fn listen(dir: &Path) -> io::Result<(Async<TcpListener>, Key)> {
    let listener = Async::<TcpListener>::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.get_ref().local_addr()?.port();
    let mut key = [0; 32];
    key[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    key[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    crate::script::write_atomic(&dir.join("session"), &serde_json::to_vec(&(port, key))?)?;
    Ok((listener, key))
}

pub async fn authenticate(socket: &mut Async<TcpStream>, key: &Key) -> io::Result<()> {
    let mut a = [0; 16];
    socket.read_exact(&mut a).await?;
    let b = Uuid::new_v4().into_bytes();
    socket.write_all(&b).await?;
    socket.write_all(proof(key, 0, &a, &b).as_ref()).await?;
    let mut tag = [0; 32];
    socket.read_exact(&mut tag).await?;
    verify(proof(key, 1, &a, &b), &tag)
}
fn verify(expected: hmac::Tag, actual: &[u8]) -> io::Result<()> {
    if expected.as_ref().ct_eq(actual).into() {
        Ok(())
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

pub fn connect(dir: &Path) -> io::Result<TcpStream> {
    let (port, key): (u16, Key) = serde_json::from_slice(&std::fs::read(dir.join("session"))?)?;
    let timeout = Duration::from_secs(3);
    let mut socket = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), timeout)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    let a = Uuid::new_v4().into_bytes();
    socket.write_all(&a)?;
    let mut b = [0; 16];
    socket.read_exact(&mut b)?;
    let mut tag = [0; 32];
    socket.read_exact(&mut tag)?;
    verify(proof(&key, 0, &a, &b), &tag)?;
    socket.write_all(proof(&key, 1, &a, &b).as_ref())?;
    Ok(socket)
}

#[test]
fn only_this_session_can_connect() {
    for valid in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (listener, mut key) = listen(dir.path()).unwrap();
        if !valid {
            key[0] ^= 1;
        }
        let path = dir.path().to_owned();
        let client = std::thread::spawn(move || connect(&path).is_ok());
        let accepted = futures_lite::future::block_on(async {
            let (mut socket, _) = listener.accept().await.unwrap();
            authenticate(&mut socket, &key).await.is_ok()
        });
        assert_eq!(accepted, valid);
        assert_eq!(client.join().unwrap(), valid);
    }
}
