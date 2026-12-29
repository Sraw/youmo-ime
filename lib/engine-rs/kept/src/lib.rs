//! What the app and the keyboard both write where they are two processes (iOS, HarmonyOS): the quick phrases
//! (`phrases`, Android's files), 自定义短语 and 常用词 (`lists`) and the clipboard's items (`clips`), one lock file a directory (`files`); `panel` is what
//! the keyboard's panels ask the engine; `confs` the host's settings files its toggles write (iOS and HarmonyOS); `journal` 开发者's
//! log. The
//! bindings convert only.

macro_rules! object {
    ($($t:tt)*) => {
        #[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
        $($t)*
    };
}

pub mod addresses;
pub mod clear_urls;
pub mod clips;
pub mod confs;
pub mod files;
pub mod journal;
pub mod lists;
pub mod panel;
pub mod phrases;
pub mod trackers;
