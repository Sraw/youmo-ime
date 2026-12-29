//! [crate::layout_page] through N-API: a page made for each listing, question or change; an import read, and saved, off
//! the calling thread, every scene of it built.

use crate::layout_page::{
    KeyboardChoices, LayoutAsk, LayoutCard, LayoutChange, LayoutInfo, LayoutOpened, LayoutPage as Page, LayoutPut,
    StyleBoard, said,
};
use crate::ohos::failed;
use crate::scene;
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{AsyncTask, ToNapiValue, TypeName, Uint8Array};
use napi_ohos::{Env, Result, Task};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

#[napi]
pub struct LayoutPage(Arc<Page>);

#[napi]
impl LayoutPage {
    /// [home] the data directory (its `layouts/`); [settings] the stored text of each of the page's keys (the layout
    /// and keyboard settings and `keyboard_layouts_offered`), the ones not set left out; [scheme] 双拼's, as
    /// stored. Throws where the files cannot be listed: nothing is then to be changed.
    #[napi(constructor, catch_unwind)]
    pub fn new(home: String, settings: HashMap<String, String>, scheme: String) -> Result<Self> {
        Page::new(&home, settings, &scheme).map(|p| LayoutPage(Arc::new(p))).map_err(|e| failed(said(&e)))
    }

    /// The app's boards first, then the user's by name.
    #[napi(catch_unwind)]
    pub fn cards(&self) -> Vec<LayoutCard> {
        self.0.cards()
    }

    /// A picked file's bytes; nothing is stored. [theme] a theme's text ([dark]: in its dark colours), told of the keys
    /// it leaves blank; null for none.
    #[napi(catch_unwind)]
    pub fn open(&self, bytes: Uint8Array, theme: Option<String>, dark: bool) -> AsyncTask<LayoutWork<LayoutOpened>> {
        let page = self.0.clone();
        let (bytes, theme) =
            (bytes.to_vec(), theme.map(|t| scene::theme(t, dark, HashMap::new(), HashMap::new(), None)));
        work(move || Ok(page.open(&bytes, theme.as_ref())))
    }

    /// What [open] took, as the user said yes to: judged again by what is there now, then written; its refusal thrown.
    #[napi(catch_unwind)]
    pub fn save(&self, bytes: Uint8Array) -> AsyncTask<LayoutWork<LayoutChange>> {
        let (page, bytes) = (self.0.clone(), bytes.to_vec());
        work(move || page.save(&bytes))
    }

    /// Where to use [id]; [imported]: just now.
    #[napi(catch_unwind)]
    pub fn ask(&self, id: String, imported: bool) -> LayoutAsk {
        self.0.ask(&id, imported)
    }

    /// The slots [asked] of [ask]'s, those [ticked]: what to store.
    #[napi(catch_unwind)]
    pub fn ticked(&self, id: String, asked: Vec<String>, ticked: Vec<String>, imported: bool) -> Vec<LayoutPut> {
        self.0.ticked(&id, &asked, &ticked, imported)
    }

    /// [panel] `number` or `symbols`; [id] empty: the app's.
    #[napi(catch_unwind)]
    pub fn use_panel(&self, panel: String, id: String) -> Result<LayoutChange> {
        self.0.use_panel(&panel, &id).map_err(|e| failed(e.to_string()))
    }

    #[napi(catch_unwind)]
    pub fn info(&self, id: String) -> LayoutInfo {
        self.0.info(&id)
    }

    #[napi(catch_unwind)]
    pub fn export_name(&self, id: String) -> String {
        self.0.export_name(&id)
    }

    #[napi(catch_unwind)]
    pub fn delete_asked(&self, id: String) -> String {
        self.0.delete_asked(&id)
    }

    /// Its file deleted; what to store.
    #[napi(catch_unwind)]
    pub fn delete(&self, id: String) -> Result<Vec<LayoutPut>> {
        self.0.delete(&id).map_err(failed)
    }

    /// The input method [im]'s 键盘: its choices; null where there is nothing to choose.
    #[napi(catch_unwind)]
    pub fn keyboards(&self, im: String) -> Option<KeyboardChoices> {
        self.0.keyboards(&im)
    }

    #[napi(catch_unwind)]
    pub fn choose(&self, im: String, value: String) -> Vec<LayoutPut> {
        self.0.choose(&im, &value)
    }

    /// 每个键盘单独设置's keyboards, those the input methods [methods] are typed on marked.
    #[napi(catch_unwind)]
    pub fn style_boards(&self, methods: Vec<String>) -> Vec<StyleBoard> {
        self.0.style_boards(&methods)
    }

    /// The ids of the user's layouts that take a split.
    #[napi(catch_unwind)]
    pub fn splitting(&self) -> Vec<String> {
        self.0.splitting()
    }
}

/// [LayoutPage::open]'s or [LayoutPage::save]'s, on libuv's thread; its error the message thrown.
pub struct LayoutWork<T: Send + 'static>(Option<Box<dyn FnOnce() -> std::result::Result<T, String> + Send>>);

fn work<T: Send + ToNapiValue + TypeName + 'static>(
    f: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
) -> AsyncTask<LayoutWork<T>> {
    AsyncTask::new(LayoutWork(Some(Box::new(f))))
}

impl<T: Send + ToNapiValue + TypeName + 'static> Task for LayoutWork<T> {
    type Output = T;
    type JsValue = T;

    fn compute(&mut self) -> Result<T> {
        let Some(f) = self.0.take() else { return Err(failed("done already".into())) };
        // a panic here would end the app: on libuv's thread nothing catches it
        catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err("the layout's check panicked".into())).map_err(failed)
    }

    fn resolve(&mut self, _env: Env, done: T) -> Result<T> {
        Ok(done)
    }
}
