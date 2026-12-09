use x86_64::instructions::port::Port;

const PCI_CONFIG_ADDR: u16 = 0x0CF8;
const PCI_CONFIG_DATA: u16 = 0x0CFC;

unsafe fn pci_read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    let addr: u32 = 0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    Port::<u32>::new(PCI_CONFIG_ADDR).write(addr);
    Port::<u32>::new(PCI_CONFIG_DATA).read()
}

unsafe fn pci_write32(bus: u8, dev: u8, func: u8, offset: u8, val: u32) {
    let addr: u32 = 0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC);
    Port::<u32>::new(PCI_CONFIG_ADDR).write(addr);
    Port::<u32>::new(PCI_CONFIG_DATA).write(val);
}

pub unsafe fn boost_pcie_gpu() -> u32 {
    let mut found = 0;
    for bus in 0..=255u8 {
        for dev in 0..32u8 {
            let id = pci_read32(bus, dev, 0, 0x00);
            if id == 0xFFFF_FFFF {
                continue;
            }
            let class_rev = pci_read32(bus, dev, 0, 0x08);
            let base_class = (class_rev >> 24) & 0xFF;

            if base_class == 0x03 {
                found += 1;
                // Enable Bus Master (bit 2) & Memory Space (bit 1)
                let cmd = pci_read32(bus, dev, 0, 0x04);
                pci_write32(bus, dev, 0, 0x04, cmd | 0x06);

                // Set PCI Latency Timer (offset 0x0C, bits 15:8) to 0xF8 for sustained DMA bursts
                let cache_lat = pci_read32(bus, dev, 0, 0x0C);
                pci_write32(bus, dev, 0, 0x0C, (cache_lat & !0x0000_FF00) | 0x0000_F800);

                // Set PCIe Max Read Request Size to 4096B (101b)
                let mut cap_ptr = (pci_read32(bus, dev, 0, 0x34) & 0xFF) as u8;
                while cap_ptr != 0 {
                    let cap_hdr = pci_read32(bus, dev, 0, cap_ptr);
                    if (cap_hdr & 0xFF) == 0x10 {
                        let dev_ctrl = pci_read32(bus, dev, 0, cap_ptr + 0x08);
                        let tuned = (dev_ctrl & !(0b111 << 12)) | (0b101 << 12);
                        pci_write32(bus, dev, 0, cap_ptr + 0x08, tuned);
                        break;
                    }
                    cap_ptr = ((cap_hdr >> 8) & 0xFF) as u8;
                }
            }
        }
    }
    found
}
