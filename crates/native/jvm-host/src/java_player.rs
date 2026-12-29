// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/net/NetConnection.java
use crate::{JavaHost, callbacks::PlayerReceiver};
use jni::{JNIEnv, errors::Result as JniResult, objects::JObject};

#[derive(Debug, Clone)]
pub struct PlayerConnection {
    pub identity: usize,
    pub address: String,
    pub uuid: String,
    pub usid: String,
    pub mobile: bool,
    pub modclient: bool,
    pub connected: bool,
    pub kicked: bool,
    pub connect_time: i64,
    pub last_received_client_snapshot: i32,
    pub last_received_client_time: i64,
    pub has_connected: bool,
    pub has_begun_connecting: bool,
    pub determining_assets: bool,
    pub receiving_assets: bool,
    pub has_disconnected: bool,
    pub view_width: f32,
    pub view_height: f32,
    pub view_x: f32,
    pub view_y: f32,
}

impl PlayerReceiver {
    pub(crate) fn update_connection(
        &mut self,
        host: &JavaHost,
        env: &mut JNIEnv,
        current: Option<&PlayerConnection>,
    ) -> JniResult<()> {
        let Some(data) = current else {
            self.connection = None;
            return env.set_field(
                &self.object,
                "con",
                "Lmindustry/net/NetConnection;",
                (&JObject::null()).into(),
            );
        };
        if self
            .connection
            .as_ref()
            .is_none_or(|(identity, _)| *identity != data.identity)
        {
            let class = host.api_class(env, "mindustry.net.NetConnection")?;
            let address = env.new_string(&data.address)?;
            let object = env.new_object(&class, "(Ljava/lang/String;)V", &[(&address).into()])?;
            self.connection = Some((data.identity, env.new_global_ref(object)?));
        }
        let (_, con) = self.connection.as_ref().unwrap();
        env.set_field(
            &self.object,
            "con",
            "Lmindustry/net/NetConnection;",
            con.as_obj().into(),
        )?;
        env.set_field(
            con,
            "player",
            "Lmindustry/gen/Player;",
            self.object.as_obj().into(),
        )?;
        for (field, value) in [("uuid", &data.uuid), ("usid", &data.usid)] {
            let text = env.new_string(value)?;
            env.set_field(con, field, "Ljava/lang/String;", (&text).into())?;
        }
        for (field, value) in [
            ("mobile", data.mobile),
            ("modclient", data.modclient),
            ("kicked", data.kicked),
            ("connected", data.connected),
            ("hasConnected", data.has_connected),
            ("hasBegunConnecting", data.has_begun_connecting),
            ("determiningAssets", data.determining_assets),
            ("receivingAssets", data.receiving_assets),
            ("hasDisconnected", data.has_disconnected),
        ] {
            env.set_field(con, field, "Z", value.into())?;
        }
        for (field, value) in [
            ("viewWidth", data.view_width),
            ("viewHeight", data.view_height),
            ("viewX", data.view_x),
            ("viewY", data.view_y),
        ] {
            env.set_field(con, field, "F", value.into())?;
        }
        env.set_field(con, "connectTime", "J", data.connect_time.into())?;
        env.set_field(
            con,
            "lastReceivedClientTime",
            "J",
            data.last_received_client_time.into(),
        )?;
        env.set_field(
            con,
            "lastReceivedClientSnapshot",
            "I",
            data.last_received_client_snapshot.into(),
        )
    }

    /// A plugin may retain the former player after PlayerLeave. Reflect the
    /// group removal without redirecting the reference to a future connection.
    pub(crate) fn detach(self, env: &mut JNIEnv) -> JniResult<()> {
        env.set_field(
            &self.object,
            "unit",
            "Lmindustry/gen/Unit;",
            (&JObject::null()).into(),
        )?;
        for field in ["added", "builder", "displayAmmo"] {
            env.set_field(&self.object, field, "Z", false.into())?;
        }
        env.set_field(&self.object, "dead", "Z", true.into())?;
        if let Some((_, con)) = self.connection {
            env.set_field(&con, "connected", "Z", false.into())?;
            env.set_field(&con, "hasDisconnected", "Z", true.into())?;
        }
        Ok(())
    }
}
