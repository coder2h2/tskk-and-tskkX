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
            if pci_read32(bus, dev, 0, 0x00) == 0xFFFF_FFFF {
                continue;
            }
            let hdr_type = (pci_read32(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let max_func = if (hdr_type & 0x80) != 0 { 8 } else { 1 };

            for func in 0..max_func {
                if pci_read32(bus, dev, func, 0x00) == 0xFFFF_FFFF {
                    continue;
                }
                let class_rev = pci_read32(bus, dev, func, 0x08);
                let base_class = (class_rev >> 24) & 0xFF;

                if base_class == 0x03 {
                    found += 1;
                    // Enable Bus Master (bit 2), Memory Space (bit 1), Mem Write & Invalidate (bit 4)
                    let cmd = pci_read32(bus, dev, func, 0x04);
                    pci_write32(bus, dev, func, 0x04, cmd | 0x16);

                    // Set PCI Latency Timer (bits 15:8) to 0xF8
                    let cache_lat = pci_read32(bus, dev, func, 0x0C);
                    pci_write32(bus, dev, func, 0x0C, (cache_lat & !0x0000_FF00) | 0x0000_F800);

                    // PCIe Capability (0x10): MaxReadReq=4KB + Relaxed Ordering + No Snoop + Disable ASPM
                    let mut cap_ptr = (pci_read32(bus, dev, func, 0x34) & 0xFF) as u8;
                    while cap_ptr != 0 {
                        let cap_hdr = pci_read32(bus, dev, func, cap_ptr);
                        if (cap_hdr & 0xFF) == 0x10 {
                            let dev_ctrl = pci_read32(bus, dev, func, cap_ptr + 0x08);
                            let tuned = (dev_ctrl & !(0b111 << 12))
                                | (0b101 << 12) // MaxReadReq = 4096B
                                | (1 << 4)      // Enable Relaxed Ordering
                                | (1 << 11);    // Enable No Snoop
                            pci_write32(bus, dev, func, cap_ptr + 0x08, tuned);

                            // Disable ASPM L0s/L1 (Link Control bits 1:0 = 00) so GPU PCIe link stays awake
                            let link_ctrl = pci_read32(bus, dev, func, cap_ptr + 0x10);
                            pci_write32(bus, dev, func, cap_ptr + 0x10, link_ctrl & !0b11);
                            break;
                        }
                        cap_ptr = ((cap_hdr >> 8) & 0xFF) as u8;
                    }
                }
            }
        }
    }
    found
}
