use std::path::PathBuf;

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jint;

use crate::server::{ServerConfig, spawn_server_background};

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sedastudio_app_SedaNative_startServer(
    mut env: JNIEnv,
    _class: JClass,
    port: jint,
    data_dir: JString,
    web_dir: JString,
    models_dir: JString,
    demo_wav_path: JString,
) -> jint {
    let get_str = |env: &mut JNIEnv, s: JString| -> Option<String> {
        env.get_string(&s).ok().map(|js| js.into())
    };

    let Some(data_s) = get_str(&mut env, data_dir) else { return -1 };
    let Some(web_s) = get_str(&mut env, web_dir) else { return -2 };
    let Some(models_s) = get_str(&mut env, models_dir) else { return -3 };
    let demo_opt = get_str(&mut env, demo_wav_path)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    let cfg = ServerConfig {
        port: (port.max(1) as u16),
        data_dir: PathBuf::from(data_s),
        web_dir: PathBuf::from(web_s),
        models_dir: PathBuf::from(models_s),
        demo_wav_path: demo_opt,
    };
    spawn_server_background(cfg)
}
