.section .text.log_hooks,"ax"
.arm
.balign 4
// Called after the firmware's strlen, before any UART FIFO polling.
.macro capture name, offset, resume
.global \name
.type \name,%function
\name:
    push {r0-r3, r12, lr}
    mov r1, r0
    add r0, r4, #\offset
    bl log_capture
    pop {r0-r3, r12, lr}
    ldr pc, =\resume
.size \name, .-\name
.endm
capture log_string, 0, 0x60093618
capture log_printf, 12, 0x600936bc
// Resume before semaphore release; preserve the firmware's lock handling.
capture log_printf_locked, 12, 0x60093744
.ltorg
