const STACK: u16 = 0x0100;

#[derive(Debug)]
#[allow(non_camel_case_types)]
#[allow(dead_code)]
pub enum AddressingMode {
    Immediate,
    ZeroPage,
    ZeroPage_X,
    ZeroPage_Y,
    Absolute,
    Absolute_X,
    Absolute_Y,
    Indirect_X,
    Indirect_Y,
    Accumulator,
    Implied,
    Relative,
    Indirect,
}

#[allow(dead_code)]
pub struct StatusFlags;

#[allow(dead_code)]
impl StatusFlags {
    pub const CARRY: u8 = 0b0000_0001;
    pub const ZERO: u8 = 0b0000_0010;
    pub const INTERRUPT_DISABLE: u8 = 0b0000_0100;
    pub const DECIMAL: u8 = 0b0000_1000;
    pub const BREAK: u8 = 0b0001_0000;
    pub const UNUSED: u8 = 0b0010_0000;
    pub const OVERFLOW: u8 = 0b0100_0000;
    pub const NEGATIVE: u8 = 0b1000_0000;
}

pub struct CPU {
    pub register_a: u8,
    pub register_x: u8,
    pub register_y: u8,
    pub pc: u16,
    pub status: u8,
    memory: [u8; 0x10000],
    pub stack_pointer: u8,
}

impl CPU {
    pub fn new() -> Self {
        CPU {
            register_a: 0,
            register_x: 0,
            register_y: 0,
            pc: 0,
            status: 0,
            memory: [0; 0x10000],
            stack_pointer: 0,
        }
    }
    fn stack_push(&mut self, data: u8) {
        self.mem_write(STACK + self.stack_pointer as u16, data);
        self.stack_pointer = self.stack_pointer.wrapping_sub(1);
    }

    fn stack_pop(&mut self) -> u8 {
        self.stack_pointer = self.stack_pointer.wrapping_add(1);
        self.mem_read(STACK + self.stack_pointer as u16)
    }
    fn get_operand_address(&self, mode: &AddressingMode) -> u16 {
        match mode {
            AddressingMode::Immediate => self.pc,

            AddressingMode::ZeroPage => self.mem_read(self.pc) as u16,

            AddressingMode::Absolute => self.mem_read_u16(self.pc),

            AddressingMode::ZeroPage_X => {
                let pos = self.mem_read(self.pc);
                let addr = pos.wrapping_add(self.register_x) as u16;
                addr
            }
            AddressingMode::ZeroPage_Y => {
                let pos = self.mem_read(self.pc);
                let addr = pos.wrapping_add(self.register_y) as u16;
                addr
            }

            AddressingMode::Absolute_X => {
                let base = self.mem_read_u16(self.pc);
                let addr = base.wrapping_add(self.register_x as u16);
                addr
            }
            AddressingMode::Absolute_Y => {
                let base = self.mem_read_u16(self.pc);
                let addr = base.wrapping_add(self.register_y as u16);
                addr
            }

            AddressingMode::Indirect_X => {
                let base = self.mem_read(self.pc);

                let ptr: u8 = (base as u8).wrapping_add(self.register_x);
                let lo = self.mem_read(ptr as u16);
                let hi = self.mem_read(ptr.wrapping_add(1) as u16);
                (hi as u16) << 8 | (lo as u16)
            }
            AddressingMode::Indirect_Y => {
                let base = self.mem_read(self.pc);

                let lo = self.mem_read(base as u16);
                let hi = self.mem_read((base as u8).wrapping_add(1) as u16);
                let deref_base = (hi as u16) << 8 | (lo as u16);
                let deref = deref_base.wrapping_add(self.register_y as u16);
                deref
            }

            AddressingMode::Relative => self.pc,

            AddressingMode::Indirect => {
                let ptr = self.mem_read_u16(self.pc);
                let lo = self.mem_read(ptr);
                // 6502 bug: JMP ($xxFF) fetches the high byte from $xx00, not $xy00
                let hi_addr = (ptr & 0xFF00) | (ptr.wrapping_add(1) & 0x00FF);
                let hi = self.mem_read(hi_addr);
                (hi as u16) << 8 | (lo as u16)
            }

            AddressingMode::Accumulator | AddressingMode::Implied => {
                panic!("mode {:?} is not supported", mode);
            }
        }
    }

    fn mem_read(&self, addr: u16) -> u8 {
        self.memory[addr as usize]
    }

    fn mem_write(&mut self, addr: u16, data: u8) {
        self.memory[addr as usize] = data;
    }

    fn mem_read_u16(&self, pos: u16) -> u16 {
        let lo = self.mem_read(pos) as u16;
        let hi = self.mem_read(pos.wrapping_add(1)) as u16;
        (hi << 8) | (lo as u16)
    }

    fn mem_write_u16(&mut self, pos: u16, data: u16) {
        let hi = (data >> 8) as u8;
        let lo = (data & 0xff) as u8;
        self.mem_write(pos, lo);
        self.mem_write(pos + 1, hi);
    }

    pub fn reset(&mut self) {
        self.register_a = 0;
        self.register_x = 0;
        self.register_y = 0;
        self.status = StatusFlags::INTERRUPT_DISABLE | StatusFlags::UNUSED;
        self.stack_pointer = 0xFD;
        self.pc = self.mem_read_u16(0xFFFC);
    }

    pub fn load(&mut self, program: Vec<u8>) {
        assert!(
            0x8000 + program.len() <= 0x10000,
            "program too large to load at 0x8000"
        );
        self.memory[0x8000..(0x8000 + program.len())].copy_from_slice(&program[..]);
        self.mem_write_u16(0xFFFC, 0x8000);
    }

    pub fn load_and_run(&mut self, program: Vec<u8>) {
        self.load(program);
        self.reset();
        self.run();
    }

    pub fn interpret(&mut self, program: Vec<u8>) {
        self.load(program);
        self.reset();
        self.run();
    }

    fn run(&mut self) {
        loop {
            if self.step() {
                return;
            }
        }
    }

    // executes one instruction; returns true only for BRK, which stops run() (the old 0x00 halt)
    pub fn step(&mut self) -> bool {
        let opcode_addr = self.pc;
        let opcode = self.mem_read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        //after writing all these opcodes ik why , AI is so goated, this took a peiece of my soul
        // the amount of times shit has crashed T_T
        match opcode {
            0x00 => {
                self.brk();
                return true;
            }
            0x01 => {
                self.ora(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x05 => {
                self.ora(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x06 => {
                self.asl(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x08 => self.php(),
            0x09 => {
                self.ora(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0x0A => self.asl_accumulator(&AddressingMode::Accumulator),
            0x0D => {
                self.ora(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x0E => {
                self.asl(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x10 => self.bpl(&AddressingMode::Relative),
            0x11 => {
                self.ora(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0x15 => {
                self.ora(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x16 => {
                self.asl(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x18 => self.clc(),
            0x19 => {
                self.ora(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0x1D => {
                self.ora(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x1E => {
                self.asl(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x20 => self.jsr(),
            0x21 => {
                self.and(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x24 => {
                self.bit(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x25 => {
                self.and(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x26 => {
                self.rol(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x28 => self.plp(),
            0x29 => {
                self.and(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0x2A => self.rol_accumulator(&AddressingMode::Accumulator),
            0x2C => {
                self.bit(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x2D => {
                self.and(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x2E => {
                self.rol(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x30 => self.bmi(&AddressingMode::Relative),
            0x31 => {
                self.and(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0x35 => {
                self.and(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x36 => {
                self.rol(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x38 => self.sec(),
            0x39 => {
                self.and(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0x3D => {
                self.and(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x3E => {
                self.rol(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x40 => self.rti(),
            0x41 => {
                self.eor(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x45 => {
                self.eor(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x46 => {
                self.lsr(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x48 => self.pha(),
            0x49 => {
                self.eor(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0x4A => self.lsr_accumulator(&AddressingMode::Accumulator),
            0x4C => self.jmp(&AddressingMode::Absolute),
            0x4D => {
                self.eor(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x4E => {
                self.lsr(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x50 => self.bvc(&AddressingMode::Relative),
            0x51 => {
                self.eor(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0x55 => {
                self.eor(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x56 => {
                self.lsr(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x58 => self.cli(),
            0x59 => {
                self.eor(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0x5D => {
                self.eor(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x5E => {
                self.lsr(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x60 => self.rts(),
            0x61 => {
                self.adc(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x65 => {
                self.adc(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x66 => {
                self.ror(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x68 => self.pla(),
            0x69 => {
                self.adc(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0x6A => self.ror_accumulator(&AddressingMode::Accumulator),
            0x6C => self.jmp(&AddressingMode::Indirect),
            0x6D => {
                self.adc(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x6E => {
                self.ror(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x70 => self.bvs(&AddressingMode::Relative),
            0x71 => {
                self.adc(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0x75 => {
                self.adc(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x76 => {
                self.ror(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x78 => self.sei(),
            0x79 => {
                self.adc(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0x7D => {
                self.adc(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x7E => {
                self.ror(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0x81 => {
                self.sta(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x84 => {
                self.sty(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x85 => {
                self.sta(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x86 => {
                self.stx(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0x88 => self.dey(),
            0x8A => self.txa(),
            0x8C => {
                self.sty(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x8D => {
                self.sta(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x8E => {
                self.stx(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0x90 => self.bcc(&AddressingMode::Relative),
            0x91 => {
                self.sta(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0x94 => {
                self.sty(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x95 => {
                self.sta(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0x96 => {
                self.stx(&AddressingMode::ZeroPage_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0x98 => self.tya(),
            0x99 => {
                self.sta(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0x9A => self.txs(),
            0x9D => {
                self.sta(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0xA0 => {
                self.ldy(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xA1 => {
                self.lda(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xA2 => {
                self.ldx(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xA4 => {
                self.ldy(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xA5 => {
                self.lda(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xA6 => {
                self.ldx(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xA8 => self.tay(),
            0xA9 => {
                self.lda(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xAA => self.tax(),
            0xAC => {
                self.ldy(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xAD => {
                self.lda(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xAE => {
                self.ldx(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xB0 => self.bcs(&AddressingMode::Relative),
            0xB1 => {
                self.lda(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0xB4 => {
                self.ldy(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xB5 => {
                self.lda(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xB6 => {
                self.ldx(&AddressingMode::ZeroPage_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0xB8 => self.clv(),
            0xB9 => {
                self.lda(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0xBA => self.tsx(),
            0xBC => {
                self.ldy(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0xBD => {
                self.lda(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0xBE => {
                self.ldx(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0xC0 => {
                self.cpy(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xC1 => {
                self.cmp(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xC4 => {
                self.cpy(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xC5 => {
                self.cmp(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xC6 => {
                self.dec(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xC8 => self.iny(),
            0xC9 => {
                self.cmp(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xCA => self.dex(),
            0xCC => {
                self.cpy(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xCD => {
                self.cmp(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xCE => {
                self.dec(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xD0 => self.bne(&AddressingMode::Relative),
            0xD1 => {
                self.cmp(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0xD5 => {
                self.cmp(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xD6 => {
                self.dec(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xD8 => self.cld(),
            0xD9 => {
                self.cmp(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0xDD => {
                self.cmp(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0xDE => {
                self.dec(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0xE0 => {
                self.cpx(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xE1 => {
                self.sbc(&AddressingMode::Indirect_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xE4 => {
                self.cpx(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xE5 => {
                self.sbc(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xE6 => {
                self.inc(&AddressingMode::ZeroPage);
                self.pc = self.pc.wrapping_add(1);
            }
            0xE8 => self.inx(),
            0xE9 => {
                self.sbc(&AddressingMode::Immediate);
                self.pc = self.pc.wrapping_add(1);
            }
            0xEA => self.nop(),
            0xEC => {
                self.cpx(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xED => {
                self.sbc(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xEE => {
                self.inc(&AddressingMode::Absolute);
                self.pc = self.pc.wrapping_add(2);
            }
            0xF0 => self.beq(&AddressingMode::Relative),
            0xF1 => {
                self.sbc(&AddressingMode::Indirect_Y);
                self.pc = self.pc.wrapping_add(1);
            }
            0xF5 => {
                self.sbc(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xF6 => {
                self.inc(&AddressingMode::ZeroPage_X);
                self.pc = self.pc.wrapping_add(1);
            }
            0xF8 => self.sed(),
            0xF9 => {
                self.sbc(&AddressingMode::Absolute_Y);
                self.pc = self.pc.wrapping_add(2);
            }
            0xFD => {
                self.sbc(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            0xFE => {
                self.inc(&AddressingMode::Absolute_X);
                self.pc = self.pc.wrapping_add(2);
            }
            _ => panic!("unknown opcode {:#04X} at {:#06X}", opcode, opcode_addr),
        }
        false
    }

    //:D time for pain time to rearrange all the function via time LETSS GOOO
    //
    //
    // ACCESS:

    fn lda(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);

        self.register_a = data;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn sta(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_a);
    }
    fn ldx(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);

        self.register_x = data;
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn stx(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_x);
    }
    fn ldy(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);

        self.register_y = data;
        self.update_zero_and_negative_flags(self.register_y);
    }
    fn sty(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        self.mem_write(addr, self.register_y);
    }
    // TRANSFER:
    fn tax(&mut self) {
        self.register_x = self.register_a;
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn txa(&mut self) {
        self.register_a = self.register_x;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn tay(&mut self) {
        self.register_y = self.register_a;
        self.update_zero_and_negative_flags(self.register_y);
    }
    fn tya(&mut self) {
        self.register_a = self.register_y;
        self.update_zero_and_negative_flags(self.register_a);
    }
    // ARITHMETIC:
    fn adc(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);

        let carry_in = if self.status & StatusFlags::CARRY != 0 {
            1
        } else {
            0
        };
        let sum = self.register_a as u16 + data as u16 + carry_in as u16;

        let carry_out = sum > 0xFF;
        let result = sum as u8;
        let overflow = (result ^ self.register_a) & (result ^ data) & StatusFlags::NEGATIVE != 0;

        self.set_flag(StatusFlags::CARRY, carry_out);
        self.set_flag(StatusFlags::OVERFLOW, overflow);
        self.register_a = result;
        self.update_zero_and_negative_flags(self.register_a);
    }
    // i was reading about this insctrction and realised this just adc with inverted bits...
    fn sbc(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = !self.mem_read(addr); // the ! should be the only change crazy

        let carry_in = if self.status & StatusFlags::CARRY != 0 {
            1
        } else {
            0
        };
        let sum = self.register_a as u16 + data as u16 + carry_in as u16;

        let carry_out = sum > 0xFF;
        let result = sum as u8;
        let overflow = (result ^ self.register_a) & (result ^ data) & StatusFlags::NEGATIVE != 0;

        self.set_flag(StatusFlags::CARRY, carry_out);
        self.set_flag(StatusFlags::OVERFLOW, overflow);
        self.register_a = result;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn inc(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let mut data = self.mem_read(addr);
        data = data.wrapping_add(1);
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);
    }
    /*decremnt
    Passenger: "Decrease me there"
    Driver: "What?"
    Passenger: "No... leave me alone! Leave me!"
    Passenger: "Put me down!"
    Passenger: "Download me there."
    Driver: "Download where?"
    Passenger: "Me stay here... bus stop, bus stop. Yes, I stay here—this is home."  */
    fn dec(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let mut data = self.mem_read(addr);
        data = data.wrapping_sub(1);
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);
    }
    fn inx(&mut self) {
        self.register_x = self.register_x.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn dex(&mut self) {
        self.register_x = self.register_x.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn iny(&mut self) {
        self.register_y = self.register_y.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_y);
    }
    fn dey(&mut self) {
        self.register_y = self.register_y.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_y);
    }
    // SHIFT:
    fn asl_accumulator(&mut self, _mode: &AddressingMode) {
        let mut data = self.register_a;
        self.set_flag(StatusFlags::CARRY, data >> 7 == 1);
        data <<= 1;
        self.register_a = data;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn asl(&mut self, mode: &AddressingMode) -> u8 {
        let addr = self.get_operand_address(mode);
        let mut data = self.mem_read(addr);

        self.set_flag(StatusFlags::CARRY, data >> 7 == 1);
        data <<= 1;
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);

        data
    }
    fn lsr_accumulator(&mut self, _mode: &AddressingMode) {
        let mut data = self.register_a;
        self.set_flag(StatusFlags::CARRY, data & 1 == 1);
        data >>= 1;
        self.register_a = data;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn lsr(&mut self, mode: &AddressingMode) -> u8 {
        let addr = self.get_operand_address(mode);
        let mut data = self.mem_read(addr);

        self.set_flag(StatusFlags::CARRY, data & 1 == 1);
        data >>= 1;
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);

        data
    }

    fn rol_accumulator(&mut self, _mode: &AddressingMode) {
        let mut data = self.register_a;
        let old_carry = self.status & StatusFlags::CARRY; // 0 or 1

        self.set_flag(StatusFlags::CARRY, data >> 7 == 1);
        data = (data << 1) | old_carry;

        self.register_a = data;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn rol(&mut self, mode: &AddressingMode) -> u8 {
        let addr = self.get_operand_address(mode);
        let mut data = self.mem_read(addr);
        let old_carry = self.status & StatusFlags::CARRY; // 0 or 1

        self.set_flag(StatusFlags::CARRY, data >> 7 == 1);
        data = (data << 1) | old_carry;

        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);

        data
    }

    //hmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmm
    fn ror_accumulator(&mut self, _mode: &AddressingMode) {
        let mut data = self.register_a;
        let old_carry = self.status & StatusFlags::CARRY; // 0 or 1

        self.set_flag(StatusFlags::CARRY, data & 1 == 1);
        data = (data >> 1) | (old_carry << 7);

        self.register_a = data;
        self.update_zero_and_negative_flags(self.register_a);
    }

    fn ror(&mut self, mode: &AddressingMode) -> u8 {
        let addr = self.get_operand_address(mode);
        let mut data = self.mem_read(addr);
        let old_carry = self.status & StatusFlags::CARRY; // 0 or 1

        self.set_flag(StatusFlags::CARRY, data & 1 == 1);
        data = (data >> 1) | (old_carry << 7);

        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);

        data
    }
    // BITWISE:
    fn and(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.register_a = self.register_a & data;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn ora(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.register_a |= data;

        self.update_zero_and_negative_flags(self.register_a);
    }
    // xor btw
    fn eor(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);
        self.register_a ^= data;

        self.update_zero_and_negative_flags(self.register_a);
    }
    fn bit(&mut self, mode: &AddressingMode) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);

        let and_result = self.register_a & data;
        self.set_flag(StatusFlags::ZERO, and_result == 0);
        self.set_flag(StatusFlags::NEGATIVE, data & 0b1000_0000 != 0);
        self.set_flag(StatusFlags::OVERFLOW, data & 0b0100_0000 != 0);
    }
    // COMPARE:
    //compair to " register" i should write better code ong
    fn compare(&mut self, mode: &AddressingMode, compare_with: u8) {
        let addr = self.get_operand_address(mode);
        let data = self.mem_read(addr);

        self.set_flag(StatusFlags::CARRY, compare_with >= data);
        self.update_zero_and_negative_flags(compare_with.wrapping_sub(data));
    }
    fn cmp(&mut self, mode: &AddressingMode) {
        self.compare(mode, self.register_a);
    }

    fn cpx(&mut self, mode: &AddressingMode) {
        self.compare(mode, self.register_x);
    }

    fn cpy(&mut self, mode: &AddressingMode) {
        self.compare(mode, self.register_y);
    }

    // BRANCH:
    //branch helper i am lazy
    fn branch(&mut self, condition: bool, mode: &AddressingMode) {
        let offset_addr = self.get_operand_address(mode);
        let jump: i8 = self.mem_read(offset_addr) as i8;
        // negative offsets sign-extend via `as u16`, wrapping_add turns that into a wrap back
        let offset = if condition { jump as u16 } else { 0 };
        self.pc = offset_addr.wrapping_add(1).wrapping_add(offset);
    }
    fn bcc(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::CARRY == 0, mode);
    }

    fn bcs(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::CARRY != 0, mode);
    }

    fn beq(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::ZERO != 0, mode);
    }

    fn bne(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::ZERO == 0, mode);
    }

    fn bpl(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::NEGATIVE == 0, mode);
    }

    fn bmi(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::NEGATIVE != 0, mode);
    }

    fn bvc(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::OVERFLOW == 0, mode);
    }

    fn bvs(&mut self, mode: &AddressingMode) {
        self.branch(self.status & StatusFlags::OVERFLOW != 0, mode);
    }
    // JUMP:
    fn jmp(&mut self, mode: &AddressingMode) {
        self.pc = self.get_operand_address(mode);
    }
    fn jsr(&mut self) {
        let target_addr = self.mem_read_u16(self.pc);
        let return_addr = self.pc.wrapping_add(1);

        self.stack_push((return_addr >> 8) as u8);
        self.stack_push((return_addr & 0xFF) as u8);

        self.pc = target_addr;
    }
    fn rts(&mut self) {
        let lo = self.stack_pop();
        let hi /* hello */= self.stack_pop();
        //why u16 cuz pc takes 2 bytes
        self.pc = u16::from_le_bytes([lo, hi]).wrapping_add(1);
    }
    fn brk(&mut self) {
        let return_addr = self.pc.wrapping_add(1);
        self.stack_push((return_addr >> 8) as u8);
        self.stack_push((return_addr & 0xFF) as u8);

        let flags = self.status | StatusFlags::BREAK | StatusFlags::UNUSED;
        self.stack_push(flags);

        self.set_flag(StatusFlags::INTERRUPT_DISABLE, true);
        self.pc = self.mem_read_u16(0xFFFE);
    }
    fn rti(&mut self) {
        self.status = self.stack_pop();
        self.set_flag(StatusFlags::BREAK, false);
        self.set_flag(StatusFlags::UNUSED, true);
        // i could have made like a helper function for this but lowkey ctrl + c and v exsist
        let lo = self.stack_pop();
        let hi = self.stack_pop();
        self.pc = u16::from_le_bytes([lo, hi]);
    }

    // STACK:
    fn pha(&mut self) {
        self.stack_push(self.register_a);
    }
    fn pla(&mut self) {
        self.register_a = self.stack_pop();
        self.update_zero_and_negative_flags(self.register_a);
    }
    // 𓃰
    fn php(&mut self) {
        let mut flags = self.status;
        flags |= StatusFlags::BREAK | StatusFlags::UNUSED;
        self.stack_push(flags);
    }
    fn plp(&mut self) {
        self.status = self.stack_pop();
        self.set_flag(StatusFlags::BREAK, false);
        self.set_flag(StatusFlags::UNUSED, true);
    }
    fn txs(&mut self) {
        self.stack_pointer = self.register_x;
    }
    fn tsx(&mut self) {
        self.register_x = self.stack_pointer;
        self.update_zero_and_negative_flags(self.register_x);
    }
    // FLAGS:
    fn clc(&mut self) {
        self.set_flag(StatusFlags::CARRY, false);
    }

    fn sec(&mut self) {
        self.set_flag(StatusFlags::CARRY, true);
    }
    fn cli(&mut self) {
        self.set_flag(StatusFlags::INTERRUPT_DISABLE, false);
    }

    fn sei(&mut self) {
        self.set_flag(StatusFlags::INTERRUPT_DISABLE, true);
    }
    fn cld(&mut self) {
        self.set_flag(StatusFlags::DECIMAL, false);
    }

    fn sed(&mut self) {
        self.set_flag(StatusFlags::DECIMAL, true);
    }
    fn clv(&mut self) {
        self.set_flag(StatusFlags::OVERFLOW, false);
    }
    // OTHER:
    //mans eating five star
    fn nop(&mut self) {
        // Do nothing
    }
    fn set_flag(&mut self, flag: u8, condition: bool) {
        if condition {
            self.status |= flag;
        } else {
            self.status &= !flag;
        }
    }
    fn update_zero_and_negative_flags(&mut self, result: u8) {
        self.set_flag(StatusFlags::ZERO, result == 0);
        self.set_flag(StatusFlags::NEGATIVE, result & StatusFlags::NEGATIVE != 0);
    }
}

//tests remove later

#[cfg(test)]
mod test {
    use super::*;

    fn step_n(cpu: &mut CPU, n: usize) {
        for _ in 0..n {
            cpu.step();
        }
    }

    #[test]
    fn test_txa_uses_x_register() {
        let mut cpu = CPU::new();
        cpu.register_x = 0x12;
        cpu.register_y = 0x34;
        cpu.txa();
        assert_eq!(cpu.register_a, 0x12);
    }

    #[test]
    fn test_ldx_sets_flags_from_x_not_a() {
        let mut cpu = CPU::new();
        cpu.load(vec![0xA2, 0xFF]); // LDX #$FF
        cpu.reset();
        cpu.step();
        assert_eq!(cpu.register_x, 0xFF);
        assert_ne!(cpu.status & StatusFlags::NEGATIVE, 0);
        assert_eq!(cpu.status & StatusFlags::ZERO, 0);
    }

    #[test]
    fn test_adc_overflow() {
        let mut cpu = CPU::new();
        cpu.load(vec![0x69, 0x50]); // ADC #$50
        cpu.reset();
        cpu.register_a = 0x50;
        cpu.step();
        assert_eq!(cpu.register_a, 0xA0);
        assert_ne!(cpu.status & StatusFlags::OVERFLOW, 0);
        assert_eq!(cpu.status & StatusFlags::CARRY, 0);
        assert_ne!(cpu.status & StatusFlags::NEGATIVE, 0);
    }

    #[test]
    fn test_sbc_overflow_and_borrow() {
        let mut cpu = CPU::new();
        cpu.load(vec![0xE9, 0xB0]); // SBC #$B0
        cpu.reset();
        cpu.register_a = 0x50;
        cpu.sec();
        cpu.step();
        assert_eq!(cpu.register_a, 0xA0);
        assert_ne!(cpu.status & StatusFlags::OVERFLOW, 0);
        assert_eq!(cpu.status & StatusFlags::CARRY, 0);
    }

    #[test]
    fn test_asl_accumulator() {
        let mut cpu = CPU::new();
        cpu.load(vec![0x0A]); // ASL A
        cpu.reset();
        cpu.register_a = 0x81;
        cpu.step();
        assert_eq!(cpu.register_a, 0x02);
        assert_ne!(cpu.status & StatusFlags::CARRY, 0);
    }

    #[test]
    fn test_branch_taken_and_not_taken() {
        // CLC; BCC +2; LDA #$FF; LDA #$42
        let mut cpu = CPU::new();
        cpu.load(vec![0x18, 0x90, 0x02, 0xA9, 0xFF, 0xA9, 0x42]);
        cpu.reset();
        step_n(&mut cpu, 3);
        assert_eq!(cpu.register_a, 0x42);

        // SEC; BCC +2 (not taken); LDA #$FF
        let mut cpu = CPU::new();
        cpu.load(vec![0x38, 0x90, 0x02, 0xA9, 0xFF]);
        cpu.reset();
        step_n(&mut cpu, 3);
        assert_eq!(cpu.register_a, 0xFF);
    }

    #[test]
    fn test_brk_pushes_pc_and_flags_and_vectors() {
        let mut cpu = CPU::new();
        cpu.load(vec![0x00]); // BRK
        cpu.reset();
        cpu.mem_write(0xFFFE, 0x34);
        cpu.mem_write(0xFFFF, 0x12);
        assert!(cpu.step()); // BRK stops run(), like the old 0x00 halt
        assert_eq!(cpu.pc, 0x1234);
        assert_eq!(cpu.stack_pointer, 0xFA);
        assert_eq!(cpu.mem_read(0x01FD), 0x80); // return PC high (0x8002)
        assert_eq!(cpu.mem_read(0x01FC), 0x02); // return PC low
        assert_eq!(
            cpu.mem_read(0x01FB),
            StatusFlags::INTERRUPT_DISABLE | StatusFlags::UNUSED | StatusFlags::BREAK
        );
        assert_ne!(cpu.status & StatusFlags::INTERRUPT_DISABLE, 0);
    }

    #[test]
    fn test_jmp_indirect_page_bug() {
        let mut cpu = CPU::new();
        cpu.load(vec![0x6C, 0xFF, 0x12]); // JMP ($12FF)
        cpu.reset();
        cpu.mem_write(0x12FF, 0x34); // target low byte
        cpu.mem_write(0x1200, 0x12); // high byte wraps within the page (6502 bug)
        cpu.mem_write(0x1300, 0x99); // would be the high byte without the bug
        cpu.step();
        assert_eq!(cpu.pc, 0x1234);
    }

    #[test]
    fn test_jsr_rts() {
        // JSR $8006; LDA #$01; BRK; LDA #$02; RTS
        let mut cpu = CPU::new();
        cpu.load(vec![0x20, 0x06, 0x80, 0xA9, 0x01, 0x00, 0xA9, 0x02, 0x60]);
        cpu.reset();
        step_n(&mut cpu, 4);
        assert_eq!(cpu.register_a, 0x01);
        assert_eq!(cpu.pc, 0x8005);
    }

    #[test]
    fn test_lda_indirect_y() {
        let mut cpu = CPU::new();
        cpu.load(vec![0xB1, 0x10]); // LDA ($10),Y
        cpu.reset();
        cpu.mem_write(0x10, 0x34);
        cpu.mem_write(0x11, 0x12);
        cpu.mem_write(0x1239, 0x77);
        cpu.register_y = 5;
        cpu.step();
        assert_eq!(cpu.register_a, 0x77);
    }

    #[test]
    fn test_reset_stack_pointer_and_status() {
        let mut cpu = CPU::new();
        cpu.load(vec![0xEA]);
        cpu.reset();
        assert_eq!(cpu.stack_pointer, 0xFD);
        assert_eq!(
            cpu.status,
            StatusFlags::INTERRUPT_DISABLE | StatusFlags::UNUSED
        );
        assert_eq!(cpu.pc, 0x8000);
    }

    #[test]
    fn test_memory_covers_full_64k_and_read_u16_wraps() {
        let mut cpu = CPU::new();
        cpu.mem_write(0xFFFF, 0xAB);
        assert_eq!(cpu.mem_read(0xFFFF), 0xAB);
        cpu.mem_write(0x0000, 0xCD);
        assert_eq!(cpu.mem_read_u16(0xFFFF), 0xCDAB);
    }
}
