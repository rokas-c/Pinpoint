//! Use the desktop compositor's GPU instead of retaining a second D3D
//! device (and its driver heaps) in the game overlay process. Two cloaked
//! layered children supply premultiplied pixels to the composition tree.
use super::*;
use ::windows::{
    Win32::{Foundation::HWND as Window, Graphics::DirectComposition::*},
    core::{Error, Result},
};
use tiny_skia::Pixmap;

struct Child(HWND);
impl Drop for Child {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

struct Layer {
    visual: IDCompositionVisual2,
    child: Child,
    buffer: Surface,
}
impl Layer {
    unsafe fn new(device: &IDCompositionDesktopDevice, parent: HWND, img: &Pixmap) -> Result<Self> {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            w!("STATIC"),
            null(),
            WS_CHILD,
            0,
            0,
            img.width() as i32,
            img.height() as i32,
            parent,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if hwnd.is_null() {
            return Err(Error::from_thread());
        }
        let child = Child(hwnd);
        let cloak: BOOL = 1;
        ::windows::core::HRESULT(DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK as u32,
            (&cloak as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        ))
        .ok()?;
        let buffer = Surface::new(img).ok_or_else(Error::from_thread)?;
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let visual = device.CreateVisual()?;
        let surface = device.CreateSurfaceFromHwnd(Window(hwnd))?;
        visual.SetContent(&surface)?;
        Ok(Self {
            visual,
            child,
            buffer,
        })
    }
    unsafe fn upload(&self, img: &Pixmap, inset: i32) -> Result<()> {
        // Windows clips child HWNDs to the parent before composition. Crop
        // at upload so the right edge survives when the sidebar is folded.
        if self.buffer.present_region(self.child.0, null(), img, inset) {
            Ok(())
        } else {
            Err(Error::from_thread())
        }
    }
}
pub struct EditorGpu {
    target: IDCompositionTarget,
    base: Layer,
    sheet: Option<Layer>,
    fade: IDCompositionEffectGroup,
    device: IDCompositionDesktopDevice,
    parent: HWND,
}
impl EditorGpu {
    pub unsafe fn new(hwnd: windows_sys::Win32::Foundation::HWND, img: &Pixmap) -> Result<Self> {
        let device: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
        let target = device.CreateTargetForHwnd(Window(hwnd), true)?;
        let base = Layer::new(&device, hwnd, img)?;
        target.SetRoot(&base.visual)?;
        let fade = device.CreateEffectGroup()?;
        Ok(Self {
            target,
            base,
            device,
            parent: hwnd,
            sheet: None,
            fade,
        })
    }
    pub unsafe fn present(&mut self, g: &Canvas) -> Result<()> {
        if !g.reused {
            self.base.upload(&g.pix, g.inset)?;
        }
        if let Some(img) = &g.sheet {
            if self.sheet.is_none() {
                let layer = Layer::new(&self.device, self.parent, img)?;
                layer.visual.SetEffect(&self.fade)?;
                self.base.visual.AddVisual(&layer.visual, true, None)?;
                self.sheet = Some(layer);
            }
            let layer = self.sheet.as_ref().unwrap();
            if !g.reused {
                layer.upload(img, g.inset)?;
            }
            let t = g.motion.panel.value;
            self.fade.SetOpacity2(t)?;
            layer.visual.SetOffsetY2(((1. - t) * 10. * g.s).round())?;
        } else if let Some(layer) = self.sheet.take() {
            self.base.visual.RemoveVisual(&layer.visual)?;
        }
        self.device.Commit()
    }
}
impl Drop for EditorGpu {
    fn drop(&mut self) {
        unsafe {
            let _ = self.target.SetRoot(None);
            let _ = self.device.Commit();
        }
    }
}
#[test]
#[ignore = "Requires Windows desktop composition"]
fn desktop_layers() {
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
            w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            32,
            32,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let _window = Child(hwnd);
        let mut g = Canvas::new(1.);
        // Simulate a folded sidebar. The backing store is wider than the
        // parent, but both layers must cover the entire 32px client area.
        g.inset = 16;
        g.pix = Pixmap::new(48, 32).unwrap();
        let mut gpu = EditorGpu::new(hwnd, &g.pix).expect("initialize desktop composition");
        g.pix.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        for row in g.pix.data_mut().as_chunks_mut::<{ 48 * 4 }>().0 {
            row[..16 * 4].fill(0);
        }
        gpu.present(&g).expect("base");
        let mut sheet = g.pix.clone();
        for pixel in sheet.data_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 1);
        }
        g.sheet = Some(sheet);
        gpu.present(&g).expect("sheet");
        g.reused = true;
        g.motion.panel.value = 0.5;
        gpu.present(&g).expect("animate");
        gpu.device.WaitForCommitCompletion().unwrap();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        std::thread::sleep(std::time::Duration::from_millis(100));
        let dc = GetDC(null_mut());
        let pixels = [4, 16, 28].map(|x| (x, GetPixel(dc, x, 16)));
        ReleaseDC(null_mut(), dc);
        ShowWindow(hwnd, SW_HIDE);
        for (x, pixel) in pixels {
            assert!(
                (90..=200).contains(&(pixel & 255))
                    && (90..=200).contains(&((pixel >> 8) & 255))
                    && pixel >> 16 < 20,
                "Expected a red/green blend at x={x}, got {pixel:x}"
            );
        }
        g.sheet = None;
        gpu.present(&g).expect("close");
        gpu.device.WaitForCommitCompletion().unwrap();
    }
}
