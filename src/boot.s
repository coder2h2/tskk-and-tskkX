.section .multiboot_header, "a"
.align 8
header_start:
    .long 0xe85250d6
    .long 0
    .long header_end - header_start
    .long -(0xe85250d6 + 0 + (header_end - header_start))

    .align 8
    .short 3
    .short 0
    .long 12
    .long _start

    .align 8
    .short 4
    .short 0
    .long 12
    .long 2

    .align 8
    .short 6
    .short 0
    .long 8

    .align 8
    .short 0
    .short 0
    .long 8
header_end:

.section .text
.code32
.global _start
_start:
    cli
    lea esp, [stack_top]
    mov edi, ebx

    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 0x80
    out dx, al
    mov dx, 0x3F8
    mov al, 0x01
    out dx, al
    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 0x03
    out dx, al
    mov dx, 0x3FA
    mov al, 0xC7
    out dx, al

    mov eax, cr0
    and ax, 0xFFFB
    or ax, 0x2
    mov cr0, eax

    mov eax, cr4
    or eax, (1 << 9) | (1 << 10)
    mov cr4, eax

    mov ecx, 6144
    xor eax, eax
    lea edx, [p4_table]
1:
    mov [edx], eax
    add edx, 4
    dec ecx
    jnz 1b

    lea eax, [p3_table]
    or eax, 0b11
    mov [p4_table], eax

    lea eax, [p2_table]
    or eax, 0b11
    mov [p3_table], eax

    lea eax, [p2_table + 4096]
    or eax, 0b11
    mov [p3_table + 8], eax

    lea eax, [p2_table + 8192]
    or eax, 0b11
    mov [p3_table + 16], eax

    lea eax, [p2_table + 12288]
    or eax, 0b11
    mov [p3_table + 24], eax

    xor ecx, ecx
    lea edx, [p2_table]
2:
    imul eax, ecx, 0x200000
    or eax, 0b10000011
    mov [edx + ecx * 8], eax
    mov dword ptr [edx + ecx * 8 + 4], 0
    inc ecx
    cmp ecx, 2048
    jne 2b

    lea eax, [p4_table]
    mov cr3, eax

    mov eax, cr4
    or eax, 1 << 5
    mov cr4, eax

    mov ecx, 0xC0000080
    rdmsr
    or eax, 1 << 8
    wrmsr

    mov eax, cr0
    or eax, 1 << 31
    mov cr0, eax

    lgdt [gdt64_pointer]
    push 0x08
    lea eax, [rust_entry64]
    push eax
    retf

.code64
rust_entry64:
    mov ax, 0x18
    mov ss, ax
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax

    lea rsp, [stack_top]
    call kernel_main
3:
    hlt
    jmp 3b

.section .bss
.align 4096
p4_table: .skip 4096
p3_table: .skip 4096
p2_table: .skip 16384
stack_bottom: .skip 16384
stack_top:

.section .rodata
.align 16
gdt64:
    .quad 0                                           /* 0x00: Null */
    .quad (1<<43) | (1<<44) | (1<<47) | (1<<53)       /* 0x08: tskk 64-bit code */
    .quad 0x00AF9A000000FFFF                          /* 0x10: Linux __KERNEL_CS (64-bit code) */
    .quad 0x00CF92000000FFFF                          /* 0x18: Linux __KERNEL_DS (64-bit data) */
gdt64_pointer:
    .word . - gdt64 - 1
    .quad gdt64
