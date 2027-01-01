// Freestanding ARM64 PIE. Check a zero-filled segment and Linux memory calls.
.text
.global _start
_start:
    adrp x20, slot
    add x20, x20, :lo12:slot
    ldr x9, [x20, #4096]
    cbnz x9, bad
    mov x0, #0
    mov x1, #8192
    mov x2, #3
    mov x3, #34
    mov x4, #-1
    mov x5, #0
    mov x8, #222 // mmap
    svc #0
    tbnz x0, #63, bad
    mov x19, x0
    mov x9, #42
    str x9, [x0, #4096]
    add x0, x0, #4096
    mov x1, #4096
    mov x2, #1
    mov x8, #226 // mprotect
    svc #0
    cbnz x0, bad
    ldr x9, [x19, #4096]
    str x9, [x20, #4096]
    mov x0, x19
    mov x1, #8192
    mov x8, #215 // munmap
    svc #0
    cbnz x0, bad
    // The test reads x0 after the interpreter exhausts its instruction budget.
    ldr x0, [x20, #4096]
    b .
bad:
    mov x0, #-1
    b .
.bss
.balign 16
slot: .skip 8192
