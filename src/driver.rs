//! Talks to ASUS's own `ATKACPI` driver, which ships with ASUS System Control Interface.
//!
//! This file holds the only `unsafe` block in the program: Windows' `DeviceIoControl`
//! has no safe equivalent in Rust.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::System::IO::DeviceIoControl;

use crate::firmware::Firmware;

const IOCTL: u32 = 0x0022_240C;
const DSTS: u32 = 0x5354_5344; // read a device's state
const DEVS: u32 = 0x5356_4544; // set a device's state

pub struct AtkAcpi(File);

impl AtkAcpi {
    pub fn open() -> io::Result<Self> {
        OpenOptions::new().read(true).write(true).open(r"\\.\ATKACPI").map(Self)
    }

    #[allow(unsafe_code)]
    fn call(&self, method: u32, device: u32, value: u32) -> io::Result<u32> {
        let input: [u32; 4] = [method, 8, device, value];
        let mut output = [0u32; 4];
        let mut returned = 0u32;
        // SAFETY: the handle in `self.0` stays open for the whole call. Both buffers live on
        // this stack frame, are aligned, and are exactly as long as the sizes passed. With no
        // OVERLAPPED structure the call is synchronous, so the driver keeps no pointer to them.
        let ok = unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
                IOCTL,
                input.as_ptr().cast(),
                size_of_val(&input) as u32,
                output.as_mut_ptr().cast(),
                size_of_val(&output) as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(output[0]) }
    }
}

impl Firmware for AtkAcpi {
    fn read_raw(&self, device: u32) -> io::Result<u32> {
        self.call(DSTS, device, 0)
    }

    fn write_raw(&self, device: u32, value: u32) -> io::Result<u32> {
        self.call(DEVS, device, value)
    }
}
