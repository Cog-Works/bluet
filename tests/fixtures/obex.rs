use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bluet::obex::{SendRequest, TransferUpdate, start_send};
use tokio::sync::mpsc;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, interface};

const LOCAL: &str = "AA:BB:CC:DD:EE:FF";
const REMOTE: &str = "11:22:33:44:55:66";
const SESSION: &str = "/org/bluez/obex/client/session1";
const TRANSFER: &str = "/org/bluez/obex/client/session1/transfer1";

#[derive(Default)]
struct State {
    calls: Vec<&'static str>,
    chosen_path: Option<PathBuf>,
    hold: bool,
    fail: bool,
}

struct Client(Arc<Mutex<State>>);
#[interface(name = "org.bluez.obex.Client1")]
impl Client {
    fn create_session(
        &self,
        remote: &str,
        options: HashMap<String, OwnedVariant>,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        assert_eq!(remote, REMOTE);
        for (key, expected) in [("Source", LOCAL), ("Target", "opp")] {
            assert_eq!(
                <&str>::try_from(options.get(key).unwrap()).unwrap(),
                expected
            );
        }
        let mut state = self.0.lock().unwrap();
        state.calls.push("CreateSession");
        Ok(SESSION.try_into().unwrap())
    }

    fn remove_session(&self, session: OwnedObjectPath) {
        assert_eq!(session.as_str(), SESSION);
        self.0.lock().unwrap().calls.push("RemoveSession");
    }
}

struct ObjectPush(Arc<Mutex<State>>);
#[interface(name = "org.bluez.obex.ObjectPush1")]
impl ObjectPush {
    async fn send_file(
        &self,
        source: &str,
        #[zbus(connection)] bus: &Connection,
    ) -> zbus::fdo::Result<(OwnedObjectPath, HashMap<String, OwnedVariant>)> {
        let (hold, fail) = {
            let mut state = self.0.lock().unwrap();
            assert_eq!(
                state.chosen_path.as_deref(),
                Some(std::path::Path::new(source))
            );
            state.calls.push("SendFile");
            (state.hold, state.fail)
        };
        if !hold {
            // Simulate a short file: completion arrives even before SendFile
            // responds. There are no pollable transfer status properties.
            let terminal = if fail { "error" } else { "complete" };
            let status = OwnedVariant::try_from(Variant::from(terminal)).unwrap();
            bus.emit_signal(
                None::<&str>,
                TRANSFER,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(
                    "org.bluez.obex.Transfer1",
                    HashMap::from([("Status", status)]),
                    Vec::<String>::new(),
                ),
            )
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))?;
        }
        Ok((
            TRANSFER.try_into().unwrap(),
            HashMap::from([
                (
                    "Status".into(),
                    OwnedVariant::try_from(Variant::from("active")).unwrap(),
                ),
                (
                    "Transferred".into(),
                    OwnedVariant::try_from(Variant::from(3u64)).unwrap(),
                ),
            ]),
        ))
    }
}

struct Transfer(Arc<Mutex<State>>);
#[interface(name = "org.bluez.obex.Transfer1")]
impl Transfer {
    fn cancel(&self) {
        self.0.lock().unwrap().calls.push("Cancel");
    }
}

struct DummyFile(PathBuf);
impl Drop for DummyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn update(events: &mut mpsc::UnboundedReceiver<TransferUpdate>) -> TransferUpdate {
    tokio::time::timeout(Duration::from_secs(8), events.recv())
        .await
        .expect("transfer update timed out")
        .expect("transfer worker exited unexpectedly")
}

#[tokio::test(flavor = "current_thread")]
async fn private_bus_passes_only_the_selected_file_and_cleans_up_success_cancel_and_failure() {
    // Never take the well-known OBEX name in a real desktop session.
    let Ok(session) = std::env::var("DBUS_SESSION_BUS_ADDRESS") else {
        eprintln!("skipping: needs a private dbus-run-session bus");
        return;
    };
    if std::env::var("DBUS_SYSTEM_BUS_ADDRESS").unwrap_or_default() != session {
        eprintln!("skipping: DBUS_SYSTEM_BUS_ADDRESS does not match the private session");
        return;
    }

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let input = DummyFile(
        std::env::temp_dir().join(format!("bluet-fixture-{}-{stamp}", std::process::id())),
    );
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&input.0)
        .unwrap()
        .write_all(b"fixture")
        .unwrap();
    let state = Arc::new(Mutex::new(State {
        chosen_path: Some(input.0.canonicalize().unwrap()),
        ..Default::default()
    }));
    let bus = Connection::session().await.unwrap();
    bus.request_name("org.bluez.obex").await.unwrap();
    bus.object_server()
        .at("/org/bluez/obex", Client(state.clone()))
        .await
        .unwrap();
    bus.object_server()
        .at(SESSION, ObjectPush(state.clone()))
        .await
        .unwrap();
    bus.object_server()
        .at(TRANSFER, Transfer(state.clone()))
        .await
        .unwrap();

    let request = || SendRequest {
        local_address: LOCAL.into(),
        remote_address: REMOTE.into(),
        path: input.0.clone(),
    };
    let (_transfer, mut events) = start_send(request()).unwrap();
    assert_eq!(
        update(&mut events).await,
        TransferUpdate::Sending { bytes: 3, total: 7 }
    );
    assert_eq!(update(&mut events).await, TransferUpdate::Finished(Ok(())));
    assert_eq!(
        state.lock().unwrap().calls,
        ["CreateSession", "SendFile", "RemoveSession"]
    );

    {
        let mut state = state.lock().unwrap();
        state.calls.clear();
        state.hold = true;
    }
    let (transfer, mut events) = start_send(request()).unwrap();
    assert!(matches!(
        update(&mut events).await,
        TransferUpdate::Sending { .. }
    ));
    transfer.cancel_and_wait().await;
    assert_eq!(
        update(&mut events).await,
        TransferUpdate::Finished(Err("File transfer canceled.".into()))
    );
    assert_eq!(
        state.lock().unwrap().calls,
        ["CreateSession", "SendFile", "Cancel", "RemoveSession"]
    );

    {
        let mut state = state.lock().unwrap();
        state.calls.clear();
        state.fail = true;
    }
    let (_transfer, mut events) = start_send(request()).unwrap();
    assert!(matches!(
        update(&mut events).await,
        TransferUpdate::Sending { .. }
    ));
    assert!(matches!(
        update(&mut events).await,
        TransferUpdate::Finished(Err(_))
    ));
    assert_eq!(
        state.lock().unwrap().calls,
        ["CreateSession", "SendFile", "Cancel", "RemoveSession"]
    );
}
