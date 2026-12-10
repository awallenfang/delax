use crate::baseview::window::BaseviewWindow;
use crate::plug::host::{SlintHost, to_baseview_host};
use baseview::Window;
use baseview::gl::GlConfig;
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::NativeSize;
use nice_plug::editor::{
    Editor, EditorHandle, HostMethods, Modifiers, ParentWindowHandle, ResizeHint, SpawnedEditor,
    VirtualKeyCode,
};
use std::cell::RefCell;
use std::error::Error;
use std::sync::Arc;

/// nice-plug [`Editor`] that hosts a Slint UI inside a baseview window.
///
/// Generic over [`SlintHost`], which supplies the Slint component and the GPU
/// registry. This is the only type a plugin has to name in its
/// `Plugin::Editor` associated type.
pub struct SlintEditor<H: SlintHost> {
    host: Arc<H>,
    size: NativeSize<u32>,
    title: String,
}

impl<H: SlintHost> SlintEditor<H> {
    pub fn new(host: Arc<H>, size: NativeSize<u32>, title: String) -> Self {
        Self { host, size, title }
    }
}

impl<H: SlintHost + 'static> Editor for SlintEditor<H> {
    type Handle = SlintEditorHandle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        let (width, height) = (self.size.width, self.size.height);
        let builder = {
            let h = self.host.clone();
            move || h.build()
        };
        let on_event: Arc<
            dyn Fn(&<H as SlintHost>::Component, &RefCell<<H as SlintHost>::Gpu>) + Send + Sync,
        > = Arc::new({
            let host = self.host.clone();
            let gui_context = gui_context.clone();
            move |app, _gpu| host.on_event(app, &gui_context)
        });
        let on_frame: Arc<
            dyn Fn(&<H as SlintHost>::Component, &RefCell<<H as SlintHost>::Gpu>) + Send + Sync,
        > = Arc::new({
            let host = self.host.clone();
            move |app, gpu| host.on_frame(app, gpu)
        });
        let on_init: Arc<
            dyn Fn(&<H as SlintHost>::Component, &RefCell<<H as SlintHost>::Gpu>) + Send + Sync,
        > = Arc::new({
            let host = self.host.clone();
            move |app, gpu| host.on_init(app, gpu)
        });
        let on_resize: Arc<
            dyn Fn(
                    &<H as SlintHost>::Component,
                    &RefCell<<H as SlintHost>::Gpu>,
                    u32,
                    u32,
                ) + Send
                + Sync,
        > = Arc::new({
            let host = self.host.clone();
            move |_app, _gpu, w, h| host.on_resized(w, h)
        });

        let window = Window::create_with_host(
            baseview::WindowSettings::new()
                .with_title(self.title.clone())
                .with_size(self.size)
                .with_parent(parent.as_ref())
                .with_fallback_scale_factor(fallback_scale_factor)
                .with_wait_for_parent(wait_for_parent)
                .with_gl_config(Some(GlConfig {
                    version: (3, 2),
                    ..Default::default()
                })),
            move |window_context| {
                Ok(BaseviewWindow::new(
                    window_context,
                    width,
                    height,
                    builder,
                    on_event,
                    on_frame,
                    on_resize,
                    on_init,
                )?)
            },
            to_baseview_host(host),
        )?;

        Ok(SpawnedEditor {
            handle: SlintEditorHandle,
            window,
        })
    }

    fn size(&self) -> NativeSize<u32> {
        self.size
    }

    fn resize_hint(&self) -> ResizeHint {
        ResizeHint::NON_RESIZABLE
    }
}

pub struct SlintEditorHandle;

impl EditorHandle for SlintEditorHandle {
    type Window = Window;
    type Error = baseview::Error;

    fn run_until_closed(window: Self::Window) -> Result<(), Self::Error> {
        window.run_until_closed()
    }

    fn set_parent(
        &self,
        parent: ParentWindowHandle,
        window: &Self::Window,
    ) -> Result<(), Self::Error> {
        window.set_parent(&parent)
    }

    fn show(&self, _window: &Self::Window) -> Result<(), Self::Error> {
        Ok(())
    }

    fn hide(&self, _window: &Self::Window) -> Result<(), Self::Error> {
        Ok(())
    }

    fn set_size(
        &self,
        new_size: NativeSize<u32>,
        window: &Self::Window,
    ) -> Result<(), Self::Error> {
        window.resize(new_size)
    }

    fn host_main_thread_callback(&self, window: &Self::Window) {
        window.host_main_thread_callback()
    }

    fn adjust_size(
        &self,
        _new_size: NativeSize<u32>,
        _window: &Self::Window,
    ) -> Option<NativeSize<u32>> {
        None
    }

    fn on_virtual_key_from_host(
        &self,
        _key_code: VirtualKeyCode,
        _is_down: bool,
        _modifiers: Modifiers,
    ) -> bool {
        false
    }

    fn state_changed(&self) {
        ()
    }

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {
        ()
    }

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {
        ()
    }
}
