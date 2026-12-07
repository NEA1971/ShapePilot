//! Printing under Windows: the Windows print dialog, and pages sent to the chosen printer as
//! pictures (rows of RGB pixels, in bands). On other systems every call says it is not there.
//!
//! This is the one place in ShapePilot with `unsafe` code (calls into Windows); it is kept small,
//! every handle is checked and released, and nothing here panics.

/// What the printer offers, in device pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Device {
    /// Dots per inch, x and y.
    pub dpi: (i32, i32),
    /// The whole sheet of paper.
    pub paper: (i32, i32),
    /// The printable part, and where it starts on the paper.
    pub printable: (i32, i32),
    pub offset: (i32, i32),
}

impl Device {
    /// Paper size in mm.
    pub fn paper_mm(&self) -> (f32, f32) {
        (mm(self.paper.0, self.dpi.0), mm(self.paper.1, self.dpi.1))
    }

    /// The margins the printer cannot print on, mm: left, top, right, bottom.
    pub fn margins_mm(&self) -> [f32; 4] {
        let right = self.paper.0 - self.offset.0 - self.printable.0;
        let bottom = self.paper.1 - self.offset.1 - self.printable.1;
        [mm(self.offset.0, self.dpi.0), mm(self.offset.1, self.dpi.1), mm(right.max(0), self.dpi.0), mm(bottom.max(0), self.dpi.1)]
    }
}

/// Why there is no printer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrintError {
    /// No printer is set up.
    NoPrinter,
    Other(String),
}

impl std::fmt::Display for PrintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrintError::NoPrinter => write!(f, "no printer"),
            PrintError::Other(s) => write!(f, "{s}"),
        }
    }
}

fn mm(px: i32, dpi: i32) -> f32 {
    if dpi > 0 { px as f32 * 25.4 / dpi as f32 } else { 0.0 }
}

#[cfg(windows)]
mod win {
    use super::{Device, PrintError};
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteDC, GetDeviceCaps, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX,
        PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY, StretchDIBits, VERTRES,
    };
    use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, PD_NOPAGENUMS, PD_NOSELECTION, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW, PrintDlgW,
    };

    /// A printer chosen in the Windows print dialog, with its drawing surface.
    pub struct Printer {
        dc: HDC,
        started: bool,
        in_page: bool,
    }

    impl Printer {
        /// Show the Windows print dialog; `None` when it was cancelled.
        pub fn choose() -> Result<Option<Printer>, PrintError> {
            let mut pd = PRINTDLGW { lStructSize: std::mem::size_of::<PRINTDLGW>() as u32, ..Default::default() };
            pd.Flags = PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE;
            pd.nCopies = 1;
            // SAFETY: `pd` is a fully initialised PRINTDLGW of the right size that lives across the call.
            let ok = unsafe { PrintDlgW(&mut pd) };
            // The dialog's own memory is not needed afterwards.
            // SAFETY: the handles came from PrintDlgW (or are null, which GlobalFree accepts).
            unsafe {
                if !pd.hDevMode.is_null() {
                    GlobalFree(pd.hDevMode);
                }
                if !pd.hDevNames.is_null() {
                    GlobalFree(pd.hDevNames);
                }
            }
            if ok == 0 {
                // SAFETY: no arguments; reads the dialog's last error.
                let err = unsafe { CommDlgExtendedError() };
                // PDERR_NODEVICES, PDERR_NODEFAULTPRN: no printer is set up.
                return match err {
                    0 => Ok(None),
                    0x1007 | 0x1008 => Err(PrintError::NoPrinter),
                    e => Err(PrintError::Other(format!("PrintDlg {e:#x}"))),
                };
            }
            if pd.hDC.is_null() {
                return Err(PrintError::NoPrinter);
            }
            Ok(Some(Printer { dc: pd.hDC, started: false, in_page: false }))
        }

        /// What the printer offers.
        pub fn device(&self) -> Device {
            // SAFETY: `self.dc` is the printer's device context from PrintDlgW, alive until drop.
            let cap = |i: u32| unsafe { GetDeviceCaps(self.dc, i as _) };
            Device {
                dpi: (cap(LOGPIXELSX), cap(LOGPIXELSY)),
                paper: (cap(PHYSICALWIDTH), cap(PHYSICALHEIGHT)),
                printable: (cap(HORZRES), cap(VERTRES)),
                offset: (cap(PHYSICALOFFSETX), cap(PHYSICALOFFSETY)),
            }
        }

        /// Begin the print job.
        pub fn start(&mut self, name: &str) -> Result<(), String> {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            let di = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: wide.as_ptr(), lpszOutput: std::ptr::null(), lpszDatatype: std::ptr::null(), fwType: 0 };
            // SAFETY: `di` and the name it points to live across the call; `self.dc` is valid.
            let job = unsafe { StartDocW(self.dc, &di) };
            if job <= 0 {
                return Err("StartDoc".into());
            }
            self.started = true;
            Ok(())
        }

        pub fn start_page(&mut self) -> Result<(), String> {
            // SAFETY: `self.dc` is valid and a document has been started.
            if unsafe { StartPage(self.dc) } <= 0 {
                return Err("StartPage".into());
            }
            self.in_page = true;
            Ok(())
        }

        pub fn end_page(&mut self) -> Result<(), String> {
            self.in_page = false;
            // SAFETY: `self.dc` is valid and a page has been started.
            if unsafe { EndPage(self.dc) } <= 0 {
                return Err("EndPage".into());
            }
            Ok(())
        }

        /// Put a picture `w` × `h` pixels (rows top to bottom, 3 bytes B, G, R per pixel, each row
        /// padded to a multiple of 4 bytes) on the page at device position `x`, `y`, stretched to
        /// `dw` × `dh` device pixels.
        pub fn picture(&mut self, bgr: &[u8], w: i32, h: i32, (x, y, dw, dh): (i32, i32, i32, i32)) -> Result<(), String> {
            let stride = ((w.max(0) as usize * 3 + 3) / 4) * 4;
            if w <= 0 || h <= 0 || bgr.len() < stride * h as usize {
                return Err("picture size".into());
            }
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Negative: rows from the top.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 24,
                biCompression: BI_RGB as _,
                ..Default::default()
            };
            // SAFETY: `bgr` holds `h` rows of `stride` bytes as the header says; `bmi` lives across
            // the call; `self.dc` is valid.
            let lines = unsafe { StretchDIBits(self.dc, x, y, dw, dh, 0, 0, w, h, bgr.as_ptr().cast(), &bmi, DIB_RGB_COLORS, SRCCOPY) };
            if lines <= 0 { Err("StretchDIBits".into()) } else { Ok(()) }
        }

        /// End the print job: the printer gets it.
        pub fn finish(mut self) -> Result<(), String> {
            if self.in_page {
                self.end_page()?;
            }
            self.started = false;
            // SAFETY: `self.dc` is valid and a document has been started.
            if unsafe { EndDoc(self.dc) } <= 0 {
                return Err("EndDoc".into());
            }
            Ok(())
        }
    }

    impl Drop for Printer {
        fn drop(&mut self) {
            // SAFETY: `self.dc` came from PrintDlgW and is released exactly once here; a job that
            // was started but not finished is cancelled first.
            unsafe {
                if self.started {
                    AbortDoc(self.dc);
                }
                DeleteDC(self.dc);
            }
        }
    }
}

#[cfg(windows)]
pub use win::Printer;

/// Elsewhere: no Windows printing.
#[cfg(not(windows))]
pub struct Printer;

#[cfg(not(windows))]
impl Printer {
    pub fn choose() -> Result<Option<Printer>, PrintError> {
        Err(PrintError::Other("only on Windows".into()))
    }
    pub fn device(&self) -> Device {
        Device::default()
    }
    pub fn start(&mut self, _name: &str) -> Result<(), String> {
        Err("only on Windows".into())
    }
    pub fn start_page(&mut self) -> Result<(), String> {
        Err("only on Windows".into())
    }
    pub fn end_page(&mut self) -> Result<(), String> {
        Err("only on Windows".into())
    }
    pub fn picture(&mut self, _bgr: &[u8], _w: i32, _h: i32, _at: (i32, i32, i32, i32)) -> Result<(), String> {
        Err("only on Windows".into())
    }
    pub fn finish(self) -> Result<(), String> {
        Err("only on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_in_mm() {
        let d = Device { dpi: (600, 600), paper: (4960, 7016), printable: (4760, 6816), offset: (100, 100) };
        let (w, h) = d.paper_mm();
        assert!((w - 209.97).abs() < 0.1 && (h - 297.0).abs() < 0.1);
        let m = d.margins_mm();
        assert!(m.iter().all(|v| (v - 4.23).abs() < 0.01), "{m:?}");
        assert!(Device::default().margins_mm().iter().all(|v| *v == 0.0));
    }
}
