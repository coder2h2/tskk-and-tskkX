
.section .rodata
.LC_str_0:
    .string "PROFILE_SAFE"
.LC_str_1:
    .string "PROFILE_PERFORMANCE"
.LC_str_2:
    .string "active_profile"
.LC_str_3:
    .string "msr_energy_bias"
.LC_str_4:
    .string "pcie_bus_master"
.text
.globl rubyc_main
rubyc_main:
    push rbp
    mov rbp, rsp
    call rb_init
    call rb_top_self
    mov rsi, rax
    xor rdi, rdi
    xor rdx, rdx
    xor rcx, rcx
    mov r8, 4
    call _rb_main_body
    call rb_shutdown
    xor eax, eax
    pop rbp
    ret

_rb_fn_m_active_profile_0:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_1]
    call rb_const_get
.Lepilogue__rb_fn_m_active_profile_0:
    leave
    ret

_rb_fn_m_msr_energy_bias_1:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 3
.Lepilogue__rb_fn_m_msr_energy_bias_1:
    leave
    ret

_rb_fn_m_pcie_bus_master_2:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 1
.Lepilogue__rb_fn_m_pcie_bus_master_2:
    leave
    ret

_rb_main_body:
    push rbp
    mov rbp, rsp
    sub rsp, 48
    mov [rbp - 8], rdi
    mov [rbp - 16], rsi
    mov [rbp - 24], rdx
    mov [rbp - 32], rcx
    mov [rbp - 40], r8
    mov rax, 1
    mov [rbp - 48], rax
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_0]
    mov rdx, [rbp - 48]
    call rb_const_set
    mov rax, 3
    mov [rbp - 48], rax
    call rb_object_class
    mov rdi, rax
    lea rsi, [rip + .LC_str_1]
    mov rdx, [rbp - 48]
    call rb_const_set
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_0
    jmp .Ldef_done_1
.Ldef_top_0:
    call rb_object_class
    mov rdi, rax
.Ldef_done_1:
    lea rsi, [rip + .LC_str_2]
    lea rdx, [rip + _rb_fn_m_active_profile_0]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_2]
    call rb_sym_intern
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_2
    jmp .Ldef_done_3
.Ldef_top_2:
    call rb_object_class
    mov rdi, rax
.Ldef_done_3:
    lea rsi, [rip + .LC_str_3]
    lea rdx, [rip + _rb_fn_m_msr_energy_bias_1]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_3]
    call rb_sym_intern
    mov rdi, [rbp - 16]
    mov rcx, [rdi]
    cmp ecx, 6
    jne .Ldef_top_4
    jmp .Ldef_done_5
.Ldef_top_4:
    call rb_object_class
    mov rdi, rax
.Ldef_done_5:
    lea rsi, [rip + .LC_str_4]
    lea rdx, [rip + _rb_fn_m_pcie_bus_master_2]
    mov rcx, 0
    call rb_def_method
    lea rdi, [rip + .LC_str_4]
    call rb_sym_intern
.Lepilogue__rb_main_body:
    leave
    ret


