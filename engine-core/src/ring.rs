//! SPSC (Single Producer, Single Consumer) lock-free ring buffer.
//!
//! Используется для команд ввода: sim-thread читает, render/UI поток пишет.
//! 64-byte cache line aligned для минимизации false sharing.

use std::sync::atomic::{AtomicUsize, Ordering};

const RING_SIZE: usize = 256; // Должна быть степень двойки
const RING_MASK: usize = RING_SIZE - 1;

/// Команда ввода
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct InputCommand {
    pub x: f32,
    pub y: f32,
    pub mat: u8,
    pub action: u8, // 0=down, 1=move, 2=up
    pub _padding: [u8; 2],
}

/// SPSC ring buffer с cache line padding.
#[repr(C, align(64))]
pub struct SpscRing {
    head: AtomicUsize, // producer writes here
    _pad1: [u8; 56],
    tail: AtomicUsize, // consumer reads here
    _pad2: [u8; 56],
    buffer: [InputCommand; RING_SIZE],
}

impl SpscRing {
    pub const fn new() -> Self {
        Self {
            head: AtomicUsize::new(0),
            _pad1: [0; 56],
            tail: AtomicUsize::new(0),
            _pad2: [0; 56],
            buffer: [InputCommand { x: 0.0, y: 0.0, mat: 0, action: 0, _padding: [0; 2] }; RING_SIZE],
        }
    }

    /// Producer: push команду. Возвращает false если буфер полон.
    pub fn push(&self, cmd: InputCommand) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);

        if (head - tail) >= RING_SIZE {
            return false; // буфер полон
        }

        let idx = head & RING_MASK;
        unsafe {
            let ptr = &self.buffer as *const _ as *mut InputCommand;
            (*ptr.add(idx)).x = cmd.x;
            (*ptr.add(idx)).y = cmd.y;
            (*ptr.add(idx)).mat = cmd.mat;
            (*ptr.add(idx)).action = cmd.action;
        }

        self.head.store(head + 1, Ordering::Release);
        true
    }

    /// Consumer: pop команду. Возвращает None если буфер пуст.
    pub fn pop(&self) -> Option<InputCommand> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);

        if tail == head {
            return None; // буфер пуст
        }

        let idx = tail & RING_MASK;
        let cmd = unsafe { *self.buffer.as_ptr().add(idx) };

        self.tail.store(tail + 1, Ordering::Release);
        Some(cmd)
    }
}

/// Глодальный ring buffer для команд ввода.
static INPUT_RING: SpscRing = SpscRing::new();

/// Push команды ввода (вызывается из JNI/UI потока).
pub fn push_input(x: f32, y: f32, mat: u8, action: u8) -> bool {
    INPUT_RING.push(InputCommand {
        x,
        y,
        mat,
        action,
        _padding: [0; 2],
    })
}

/// Pop команды ввода (вызывается из sim-thread).
pub fn pop_input() -> Option<InputCommand> {
    INPUT_RING.pop()
}
