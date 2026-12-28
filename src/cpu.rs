use std::ptr::addr_of;

const STACK: u16 = 0x0100;

#[derive(Debug)]
#[allow(non_camel_case_types)]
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
    NoneAddressing,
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
    memory: [u8; 0xFFFF],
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
            memory: [0; 0xFFFF],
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

            AddressingMode::NoneAddressing => {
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
        let hi = self.mem_read(pos + 1) as u16;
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
        self.pc = self.mem_read_u16(0xFFFC);
    }

    pub fn load(&mut self, program: Vec<u8>) {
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
            let code = self.mem_read(self.pc);
            self.pc += 1;

            match code {
                0xA9 => {
                    self.lda(&AddressingMode::Immediate);
                    self.pc += 1;
                }
                0xA5 => {
                    self.lda(&AddressingMode::ZeroPage);
                    self.pc += 1;
                }
                0xAD => {
                    self.lda(&AddressingMode::Absolute);
                    self.pc += 2;
                }
                0xAA => self.tax(),
                0xE8 => self.inx(),
                0x85 => {
                    self.sta(&AddressingMode::ZeroPage);
                    self.pc += 1;
                }

                0x95 => {
                    self.sta(&AddressingMode::ZeroPage_X);
                    self.pc += 1;
                }
                0x00 => return,
                _ => todo!(),
            }
        }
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
        self.update_zero_and_negative_flags(self.register_a);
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
        self.register_a = self.register_y;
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
    fn asl_accumulator(&mut self) {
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
    fn lsr_accumulator(&mut self) {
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

    fn rol_accumulator(&mut self) {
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
    fn ror_accumulator(&mut self) {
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
    fn branch(&mut self, condition: bool) {
        if condition {
            let jump: i8 = self.mem_read(self.pc) as i8;
            let jump_addr = self.pc.wrapping_add(1).wrapping_add(jump as u16);

            self.pc = jump_addr;
        }
    }
    fn bcc(&mut self) {
        self.branch(self.status & StatusFlags::CARRY == 0);
    }

    fn bcs(&mut self) {
        self.branch(self.status & StatusFlags::CARRY != 0);
    }

    fn beq(&mut self) {
        self.branch(self.status & StatusFlags::ZERO != 0);
    }

    fn bne(&mut self) {
        self.branch(self.status & StatusFlags::ZERO == 0);
    }

    fn bpl(&mut self) {
        self.branch(self.status & StatusFlags::NEGATIVE == 0);
    }

    fn bmi(&mut self) {
        self.branch(self.status & StatusFlags::NEGATIVE != 0);
    }

    fn bvc(&mut self) {
        self.branch(self.status & StatusFlags::OVERFLOW == 0);
    }

    fn bvs(&mut self) {
        self.branch(self.status & StatusFlags::OVERFLOW != 0);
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

    fn cld(&mut self) {
        self.set_flag(StatusFlags::DECIMAL, false);
    }

    fn cli(&mut self) {
        self.set_flag(StatusFlags::INTERRUPT_DISABLE, false);
    }

    fn clv(&mut self) {
        self.set_flag(StatusFlags::OVERFLOW, false);
    }
    fn sec(&mut self) {
        self.set_flag(StatusFlags::CARRY, true);
    }
    fn sei(&mut self) {
        self.set_flag(StatusFlags::INTERRUPT_DISABLE, true);
    }
    fn sed(&mut self) {
        self.set_flag(StatusFlags::DECIMAL, true);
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
