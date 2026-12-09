// The entries of `by_hash::CODE`: data only, read by the code there (which says what
// an entry means); not part of the translator's identity (`crate::sources`): each
// program's cache key takes what applies to it (`crate::emit::rules_for`).
{
// PS_PedTexturedCutOutTint_Zero's entry into its ordered section with no earlier wave to
// wait for: the stretch of the entries of its ten builds below, from the first read of
// s18 (+0x00) to the last read of the exiting wave's id (+0x88). The words are those of
// the title's code but the nine marked.
const POPS_NOTHING_TO_WAIT_FOR: &[u32] = &[
    0xBE81_0380, // +0x00 s_mov_b32 s1, 0 (s_bfe_u32 s1, s18, 28, 2 in the title's code: the packer)
    0xBF80_0000, // +0x04 s_nop 0 (the literal of the s_bfe_u32)
    0x7E18_0F0C, // +0x08 v_cvt_u32_f32 v12, v12
    0x7E1C_0F0E, // +0x0c v_cvt_u32_f32 v14, v14
    0xBE82_0381, // +0x10 s_mov_b32 s2, 1 (s_bfe_u32 s2, s18, 0, 10: the wave's own id)
    0xBF80_0000, // +0x14 s_nop 0
    0x7E16_0F0B, // +0x18 v_cvt_u32_f32 v11, v11
    0x8F01_8101, // +0x1c s_lshl_b32 s1, s1, 1
    0x3418_1886, // +0x20 v_lshlrev_b32 v12, 6, v12
    0x341C_1C8B, // +0x24 v_lshlrev_b32 v14, 11, v14
    0xBE85_0380, // +0x28 s_mov_b32 s5, 0 (s_bfe_u32 s5, s18, 16, 10: the newest overlapped wave's id)
    0xBF80_0000, // +0x2c s_nop 0
    0xBE84_0702, // +0x30 s_not_b32 s4, s2
    0xBE80_0380, // +0x34 s_mov_b32 s0, 0 (s_lshr_b32 s0, s18, 31: whether an earlier wave overlaps)
    0x8801_8101, // +0x38 s_or_b32 s1, s1, 1
    0x8105_0405, // +0x3c s_add_i32 s5, s5, s4
    0xD772_000B, // +0x40 v_or3_b32 v11, v12, v11, v14
    0x043A_170C, // +0x44
    0x7E08_0F04, // +0x48 v_cvt_u32_f32 v4, v4
    0xBF06_8000, // +0x4c s_cmp_eq_u32 s0, 0
    0xB981_1019, // +0x50 s_setreg_b32 hwreg(HW_REG_POPS_PACKER, 0, 3), s1
    0x8580_807E, // +0x54 s_cselect_b64 s[0:1], exec, 0
    0x8102_0481, // +0x58 s_add_i32 s2, 1, s4 (src_pops_exiting_wave_id for the 1)
    0x3418_1690, // +0x5c v_lshlrev_b32 v12, 16, v11
    0x3616_08FF, // +0x60 v_and_b32 v11, lit(0x0000ffff), v4
    0x0000_FFFF, // +0x64
    0xBF08_0502, // +0x68 s_cmp_gt_u32 s2, s5
    0x8582_807E, // +0x6c s_cselect_b64 s[2:3], exec, 0
    0xD76F_0004, // +0x70 v_lshl_or_b32 v4, v11, 4, 15
    0x023D_090B, // +0x74
    0x8880_0200, // +0x78 s_or_b64 s[0:1], s[0:1], s[2:3]
    0x87EA_007E, // +0x7c s_and_b64 vcc, exec, s[0:1]
    0xBF87_0004, // +0x80 s_cbranch_vccnz to +0x94 (past the wait)
    0xBF8E_FFFF, // +0x84 s_sleep 0xffff
    0x8100_0481, // +0x88 s_add_i32 s0, 1, s4 (src_pops_exiting_wave_id for the 1)
];
&[
    // CS_DefragHeap_ComputeRelocations: thread groups of 128, two console waves, LDS.
    //
    // What the program does, between its `s_barrier`s (LDS offsets in bytes):
    //   0x000-0x0b0  thread 0 zeroes LDS[0], [4], [8] and copies six constants to [12]..[32].
    //   0x0b4-0x5e4  the scan. Threads 0..63 (`v_cmpx_gt_u32 64, v0` at 0xcc: console wave 0)
    //                walk the heap's blocks up from the first (LDS[20]) and list the free ones
    //                of two units or more: tag word to LDS[0x2024 + 4n], footer offset to
    //                LDS[0x3024 + 4n], count in LDS[4]. Threads 64..127 (the other lanes, 0x34c:
    //                wave 1) walk down from the last block's footer (LDS[16]) and list the used
    //                ones: tag word to LDS[0x24 + 4n], header offset to LDS[0x1024 + 4n], count
    //                in LDS[0].
    //   0x5e8-0x618  thread 0 clamps both counts to the lists' capacity (LDS[12]).
    //   0x61c-0x8f4  every thread t takes the used blocks t, t + 128, ... and looks for room in
    //                the free blocks in list order, claiming it with `ds_cmpst_rtn_b32` on the
    //                free block's word (retried until it holds or the room is gone); a block
    //                that found room takes a slot of the output with `ds_add_rtn_u32` on LDS[8].
    //   0x8f8-0xa68  per thread: the lists' tags written back to the heap.
    //   0xa6c-       thread 0 writes (LDS[8], 1, 1), the number of moves, to a buffer of its
    //                own (by its shape the arguments of a later dispatch).
    //
    // What the two console waves of a group share through LDS. In the scan: nothing but the
    // constants thread 0 wrote before the first barrier. Wave 0 reads and writes LDS[4] and the
    // lists at 0x2024 and 0x3024 only; wave 1 LDS[0] and the lists at 0x24 and 0x1024 only.
    // After the barrier at 0x5e4 they share everything, and the code is written for that: the
    // counts and the lists are only read (0x624-0x6cc, 0x8cc, 0x900-0xa28) except the free
    // blocks' words, which change by compare-and-store alone (0x7a4), and LDS[8], by atomic
    // add alone (0x898). No lane relies on what another lane of its wave did an instruction
    // earlier, so from 0x5e4 on the program is right a lane at a time, as every multi-wave
    // program with LDS is translated; the order in which threads win a free block or an output
    // slot is as open on the console (its two waves race) as on the host.
    //
    // The scan is the part that needs a wave of 64, and no exchange between host waves can
    // give it one: the two console waves run different loops for different numbers of rounds,
    // so a group barrier inside either would wait for threads that never come. But the scan is
    // a serial walk that the console only spreads over a wave. Each round takes the next 64
    // blocks: lane i walks i blocks on from the round's first (0x15c-0x1d0, the loop that ends
    // for a lane when `s21 >= v0`) and holds block i, or -1 once the walk passes the heap's
    // end (0x154, 0x1c8); the lanes whose block qualifies (0x214-0x234) take the list slots
    // LDS[4] + `v_mbcnt` (0x24c-0x26c) and store while the slot is below the capacity
    // (0x274-0x288); lane 63 adds `s_bcnt1_i32_b64` of them to LDS[4] (0x2b4-0x2c4) and, if
    // it held a block, the list is not full and the heap not at its end, steps to block 64
    // (0x2d8-0x31c), which `v_readlane_b32 ..., 63` hands the next round as its first
    // (0x32c-0x348). So block n of the walk is lane n % 64 of round n / 64, its list slot is
    // the number of qualifying blocks before it, and the walk goes on, round by round, to the
    // heap's end or to the first round's end at which the count has reached the capacity
    // (blocks that qualify past the capacity are counted and not stored; the clamp at 0x5e8
    // takes the count back). Wave 1's scan (0x34c-0x5d8) is the same downwards with `v0 - 64`
    // for the lane, a signed compare against the first block (0x3f4, 0x468, 0x578) and "used"
    // (0x4b8) for the test.
    //
    // The replacement is that walk, done once by one lane for each console wave (thread 0
    // for wave 0, thread 64 for wave 1; all other threads skip it): the same blocks' tags
    // loaded (each once, where the console's lanes load it up to 64 times over) and no
    // other dword of the heap, the same words to the same LDS dwords, the same final counts.
    // It keeps the console's rounds (an inner loop of 64, an outer one), so no loop runs
    // more often than the console's, which matters where the translation cuts loops short
    // (`lower::LOOP_LIMIT`). It has no cross-lane instruction, and it is itself valid console
    // code with the same result. Registers: it writes v5..v12 and s2, s3, which the code after
    // 0x5dc sets before reading (the console's scan leaves v2, v5..v11, v14, v15 and
    // s2..s7, s14, s18..s25 behind as scratch too); it reads v0, v4, v24, v25 and the heap's
    // descriptor (s8..s11) and touches no other register.
    //
    // Checked outside the translator by interpreting both codes, the console's in waves of 64
    // and the replacement a lane at a time, on well-formed and on arbitrary heaps: LDS after
    // the scan and the heap dwords read are identical, and so are the program's final outputs
    // wherever the order of the atomics is fixed.
    // The program 02384a60fda6f2d0 (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 2880,
        fnv: 0xbb0a_7864_d480_5479,
        from: 0xcc,
        to: 0x5dc,
        every_host: false,
        words: DEFRAG_SCAN,
    },
    // The same program in another build, 22338086ea4c5364: 2880 bytes too, and outside
    // 0xcc..0x5dc its instruction words are those of 02384a60fda6f2d0 but for the payloads of the
    // two `v_nop`s at 0x0 and 0xc. Inside, the compiler ordered independent instructions
    // otherwise: the moves at 0x130/0x138, 0x208/0x20c and 0x3d4/0x3d8 swapped, the operands of
    // `s_and_b64` at 0x230 commuted. So what the replacement reads (v0, v4, v24, v25, s8..s11,
    // set before 0xcc) and what the code after 0x5dc reads of it are the same.
    Code {
        len: 2880,
        fnv: 0xd18d_1f34_9527_02ae,
        from: 0xcc,
        to: 0x5dc,
        every_host: false,
        words: DEFRAG_SCAN,
    },
    // CalcChunkOffsets (the tessellation's compute pass): the mesh dispatch record it writes.
    //
    // A mesh dispatch of the console has one dimension. Its indirect signature is a single
    // mesh argument of 12 bytes (the title's descriptor at 0x1424794E8), its direct call is
    // always (x, 1, 1) (`gctx_dispatch_mesh` 0x14555E640), and the console's mesh programs
    // read the group's x alone: a record means x groups whatever its second and third
    // dwords hold. On the host the same 12 bytes are the three counts of `DispatchMesh`, and
    // the dispatch runs x * y * z groups. The host reads the record itself, so the rule
    // "x groups" can be kept only where a record is written. Every writer of mesh records
    // stores (x, 1, 1) (the batch cull's InitArgs; the frame heap's defaults, the title's
    // constant at 0x14615D5E0) but this program: at 0x24c it stores v[4:7] = (the groups of
    // the three chunk sizes summed at 0x224, 0, 0, 0), the record
    // `pass_meshlet_tess_draw_groups_q` 0x14325B330 executes, which on the host is a dispatch
    // of x * 0 * 0 groups: every tessellated draw empty.
    //
    // The replacement stores (x, 1, 1, 0): the two moves of 0 into v5 and v6 at 0x1c4 and
    // 0x1c8 become moves of 1. Nothing reads v5 or v6 between them and the store at 0x24c
    // (the stores at 0x230-0x240 take v[14:17], v[0:3] and v[10:13]), and v7, the record's
    // fourth dword, stays 0. On the console the code is as valid and draws the same.
    // The program 792af18f4ca4c474 (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 768,
        fnv: 0x89a2_528d_b866_59d0,
        from: 0x1c4,
        to: 0x1cc,
        every_host: true,
        words: &[
            0x7E0A_0281, // 1c4 v_mov_b32 v5, 1
            0x7E0C_0281, // 1c8 v_mov_b32 v6, 1
        ],
    },
    // PS_PedTexturedCutOutTint_Zero, ten builds: the console's lowering of rasterizer-ordered
    // views (primitive-ordered pixel shading). Their stage word SPI_SHADER_PGM_RSRC2_PS (stage
    // data +0x128) has LOAD_COLLISION_WAVEID (bit 25) set, the only ten of the title's pixel
    // programs with it, so the hardware loads the collision wave id into s18, the register
    // after the user registers. The stretch (`POPS_NOTHING_TO_WAIT_FOR`, at 0x2d3c in the
    // builds of 12,544 bytes of code and at 0x2f94 in those of 13,120; the same words in all
    // ten) decodes it: bits 28-29 the packer, written to HW_REG_POPS_PACKER (+0x50); bits 0-9
    // the wave's own id; bits 16-25 the newest earlier wave that covers a pixel of this one;
    // bit 31 whether there is one. With bit 31 clear, s[0:1] = EXEC (+0x54) and the branch at
    // +0x80 skips the wait; else, unless the newest overlapped wave has already gone, the wave
    // sleeps at +0x84 and reads src_pops_exiting_wave_id (operand 239) until it has. Behind
    // the stretch the program reads and writes three UAVs at the pixel (the images of the
    // table at 0x1de0, 0x1e00, 0x1e60: loads with glc dlc, stores with glc) and sends
    // MSG_ORDERED_PS_DONE.
    //
    // The host has neither value, and the translator refuses both. The replacement decodes
    // the collision wave id 1 (wave 1, packer 0, nothing overlapping: bit 31 clear) and reads
    // 1 for the exiting wave. For a wave that has nothing to wait for, that is the title's own
    // path: s[0:1] = EXEC, the branch skips the wait. What differs is only in values nothing
    // reads behind the stretch: s1, s2, s4, s5, SCC and the packer's field (s[0:1], s[4:5] and
    // VCC are written right after it, s[2:3] before any read on either way on, the fall-through
    // and the branch to the end of the section). The exiting id is 1 and not 0 so that the
    // loop, if it were entered, would leave after one round (1 + !1 = 0xffffffff is above
    // s5 = 0 + !1); with 0 it would never leave.
    //
    // Every wave so runs the section at once, with no wait of its own: the ordering the
    // console's wait gives comes from the three UAVs declared rasterizer ordered
    // (`by_hash::ORDERED_VIEWS`), under which the host orders the accesses of overlapping
    // fragments at one pixel in primitive order.
    // The program 8c5ae9ea0f2158eb (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 12544,
        fnv: 0xc0b5_fee4_8189_eac6,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, a76619e2dcb45652.
    Code {
        len: 12544,
        fnv: 0x0d3d_a701_c314_2bfc,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, aafcf40b30b9df18.
    Code {
        len: 12544,
        fnv: 0x9dae_2159_b3ba_f2da,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, c1dacd75698a5db8.
    Code {
        len: 12544,
        fnv: 0x360c_f888_fda3_ba53,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, c94ff21793ffd81e.
    Code {
        len: 12544,
        fnv: 0xb9e3_5213_7512_6957,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, f0296ce9fbe481cb.
    Code {
        len: 12544,
        fnv: 0x6e52_c079_642e_05b6,
        from: 0x2d3c,
        to: 0x2dc8,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, 09cee52e3ebbdf51.
    Code {
        len: 13120,
        fnv: 0xafe8_a8de_c021_bf16,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, 1b1bee1ab00a82b5.
    Code {
        len: 13120,
        fnv: 0x666d_e27d_4f9d_bbb1,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, 5ac9e7769a54e90c.
    Code {
        len: 13120,
        fnv: 0x05f9_7ee1_33cf_94b3,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // The same, bb3f113d13bd2788.
    Code {
        len: 13120,
        fnv: 0x3865_f318_9dcb_baa7,
        from: 0x2f94,
        to: 0x3020,
        every_host: true,
        words: POPS_NOTHING_TO_WAIT_FOR,
    },
    // PS_VoxelizeVisiblity: v56 is a park for scalars, lanes 0-4 (`v_writelane_b32` /
    // `v_readlane_b32`, and no other instruction names v56). The lane mask s[34:35] is parked
    // in lanes 3 and 4 at 0xa18/0xa38 and taken back at 0xe44/0xe4c; later, in the block
    // 0x2dac-0x31f0, which only the fall-through enters and leaves (no branch from outside
    // lands in 0x2dfc-0x3188 and none inside leaves it), s59 alone is parked in lane 3
    // (0x2df8) and taken back (0x3184). Where the two ways meet behind that block (0x3378),
    // the translator holds lane 3 as a mask on one edge and an opaque scalar on the other, and
    // refuses the program at 0x1020 ("an opaque lane mask"), though nothing reads lane 3 after
    // 0x3184 (the only later read of v56 is lane 0, at 0x3c6c, and no branch goes back to
    // 0xe44).
    //
    // The replacement parks s59 in lane 5, which no instruction of the program writes or
    // reads: the lane operand of the `v_writelane_b32` at 0x2df8 (its second word, 0x2dfc) and
    // of the `v_readlane_b32` at 0x3184 (0x3188). The write dominates the read and nothing
    // between writes lane 5, so s59 comes back the same, and lane 3 keeps the mask's low word,
    // which nothing reads either. On the console the code is as valid and does the same. The
    // stretch is every word from 0x2df8 to 0x3188 (whole instructions, from the
    // `v_writelane_b32` to the `v_readlane_b32`), the title's but those two.
    // The program 405bfb31f54125ae (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 17024,
        fnv: 0xa936_ffd2_ae90_59be,
        from: 0x2df8,
        to: 0x318c,
        every_host: true,
        words: &[
                0xD761_0038, // 2df8 v_writelane_b32 v56, s59 (the lane in the next word)
                0x0001_0A3B, // 2dfc the lane of v_writelane_b32 v56, s59 at 0x2df8: 5 (3 in the title's code)
                0xF408_1504, // 2e00 s_load_dwordx4 s[84:87], s[8:9], 0x000060
                0xFA00_0060, // 2e04
                0x812E_FF68, // 2e08 s_add_i32 s46, s104, lit(0x00000850)
                0x0000_0850, // 2e0c
                0xBE80_045E, // 2e10 s_mov_b64 s[0:1], s[94:95]
                0xBF8C_C07F, // 2e14 s_waitcnt lgkmcnt(0)
                0xF430_052A, // 2e18 s_buffer_load_dwordx16 s[20:35], s[84:87], s31
                0x3E00_0000, // 2e1c
                0xF430_0C2A, // 2e20 s_buffer_load_dwordx16 s[48:63], s[84:87], s92
                0xB800_0000, // 2e24
                0xBF8C_C07F, // 2e28 s_waitcnt lgkmcnt(0)
                0x7E10_0218, // 2e2c v_mov_b32 v8, s24
                0x0210_1014, // 2e30 v_cndmask_b32 v8, s20, v8, vcc
                0xD501_0008, // 2e34 v_cndmask_b32 v8, v8, s28, s[2:3]
                0x0008_3908, // 2e38
                0xD501_0008, // 2e3c v_cndmask_b32 v8, v8, s32, s[4:5]
                0x0010_4108, // 2e40
                0xD501_0008, // 2e44 v_cndmask_b32 v8, v8, s48, s[6:7]
                0x0018_6108, // 2e48
                0xF430_092A, // 2e4c s_buffer_load_dwordx16 s[36:51], s[84:87], s46
                0x5C00_0000, // 2e50
                0xD501_0008, // 2e54 v_cndmask_b32 v8, v8, s52, s[18:19]
                0x0048_6908, // 2e58
                0xD501_0008, // 2e5c v_cndmask_b32 v8, v8, s56, s[12:13]
                0x0030_7108, // 2e60
                0xD501_0008, // 2e64 v_cndmask_b32 v8, v8, s60, s[16:17]
                0x0040_7908, // 2e68
                0xF430_0D2A, // 2e6c s_buffer_load_dwordx16 s[52:67], s[84:87], s88
                0xB000_0000, // 2e70
                0xBF8C_C07F, // 2e74 s_waitcnt lgkmcnt(0)
                0xBEC2_047E, // 2e78 s_mov_b64 s[66:67], exec
                0x3412_1084, // 2e7c v_lshlrev_b32 v9, 4, v8
                0x7E10_0238, // 2e80 v_mov_b32 v8, s56
                0x0210_1034, // 2e84 v_cndmask_b32 v8, s52, v8, vcc
                0xD501_0008, // 2e88 v_cndmask_b32 v8, v8, s60, s[2:3]
                0x0008_7908, // 2e8c
                0xD501_0008, // 2e90 v_cndmask_b32 v8, v8, s64, s[4:5]
                0x0010_8108, // 2e94
                0xBEC0_047E, // 2e98 s_mov_b64 s[64:65], exec
                0xD501_0008, // 2e9c v_cndmask_b32 v8, v8, s36, s[6:7]
                0x0018_4908, // 2ea0
                0xD501_0008, // 2ea4 v_cndmask_b32 v8, v8, s40, s[18:19]
                0x0048_5108, // 2ea8
                0xD501_0008, // 2eac v_cndmask_b32 v8, v8, s44, s[12:13]
                0x0030_5908, // 2eb0
                0xD501_0008, // 2eb4 v_cndmask_b32 v8, v8, s48, s[16:17]
                0x0040_6108, // 2eb8
                0x341C_1085, // 2ebc v_lshlrev_b32 v14, 5, v8
                0x7E28_0509, // 2ec0 v_readfirstlane_b32 s20, v9
                0x7DA4_1214, // 2ec4 v_cmpx_eq_u32 exec, s20, v9
                0xBEC4_047E, // 2ec8 s_mov_b64 s[68:69], exec
                0xBEC6_047E, // 2ecc s_mov_b64 s[70:71], exec
                0x7E30_050E, // 2ed0 v_readfirstlane_b32 s24, v14
                0x7DA4_1C18, // 2ed4 v_cmpx_eq_u32 exec, s24, v14
                0xF408_0F07, // 2ed8 s_load_dwordx4 s[60:63], s[14:15], s20
                0x2800_0000, // 2edc
                0xF40C_0D31, // 2ee0 s_load_dwordx8 s[52:59], s[98:99], s24
                0x3000_0000, // 2ee4
                0xBF8C_C07F, // 2ee8 s_waitcnt lgkmcnt(0)
                0xBF80_0000, // 2eec s_nop 0x0000
                0xBF80_0000, // 2ef0 s_nop 0x0000
                0xF080_010A, // 2ef4 image_sample v8, [v28,v29], s[52:59], s[60:63] dim:SQ_RSRC_IMG_2D
                0x01ED_081C, // 2ef8
                0x0000_001D, // 2efc
                0xBEC6_3A46, // 2f00 s_andn2_wrexec_b64 s[70:71], s[70:71]
                0xBF89_FFF2, // 2f04 s_cbranch_execnz label_2ED0
                0xBEFE_0444, // 2f08 s_mov_b64 exec, s[68:69]
                0xBEC2_3A42, // 2f0c s_andn2_wrexec_b64 s[66:67], s[66:67]
                0xBF89_FFEB, // 2f10 s_cbranch_execnz label_2EC0
                0xBEFE_0440, // 2f14 s_mov_b64 exec, s[64:65]
                0xF430_112A, // 2f18 s_buffer_load_dwordx16 s[68:83], s[84:87], s88
                0xB000_0000, // 2f1c
                0x7E12_0219, // 2f20 v_mov_b32 v9, s25
                0xF430_0D2A, // 2f24 s_buffer_load_dwordx16 s[52:67], s[84:87], s92
                0xB800_0000, // 2f28
                0xBE98_047E, // 2f2c s_mov_b64 s[24:25], exec
                0x0212_1215, // 2f30 v_cndmask_b32 v9, s21, v9, vcc
                0xBE94_047E, // 2f34 s_mov_b64 s[20:21], exec
                0xD501_0009, // 2f38 v_cndmask_b32 v9, v9, s29, s[2:3]
                0x0008_3B09, // 2f3c
                0xD501_0009, // 2f40 v_cndmask_b32 v9, v9, s33, s[4:5]
                0x0010_4309, // 2f44
                0xBF8C_C07F, // 2f48 s_waitcnt lgkmcnt(0)
                0x7E1C_0249, // 2f4c v_mov_b32 v14, s73
                0xD501_0009, // 2f50 v_cndmask_b32 v9, v9, s53, s[6:7]
                0x0018_6B09, // 2f54
                0x021C_1C45, // 2f58 v_cndmask_b32 v14, s69, v14, vcc
                0xD501_0009, // 2f5c v_cndmask_b32 v9, v9, s57, s[18:19]
                0x0048_7309, // 2f60
                0xD501_000E, // 2f64 v_cndmask_b32 v14, v14, s77, s[2:3]
                0x0008_9B0E, // 2f68
                0xD501_0009, // 2f6c v_cndmask_b32 v9, v9, s61, s[12:13]
                0x0030_7B09, // 2f70
                0xD501_000E, // 2f74 v_cndmask_b32 v14, v14, s81, s[4:5]
                0x0010_A30E, // 2f78
                0xD501_0009, // 2f7c v_cndmask_b32 v9, v9, s65, s[16:17]
                0x0040_8309, // 2f80
                0xD501_000E, // 2f84 v_cndmask_b32 v14, v14, s37, s[6:7]
                0x0018_4B0E, // 2f88
                0xD501_000E, // 2f8c v_cndmask_b32 v14, v14, s41, s[18:19]
                0x0048_530E, // 2f90
                0xD501_000E, // 2f94 v_cndmask_b32 v14, v14, s45, s[12:13]
                0x0030_5B0E, // 2f98
                0xD501_000F, // 2f9c v_cndmask_b32 v15, v14, s49, s[16:17]
                0x0040_630E, // 2fa0
                0x341C_1284, // 2fa4 v_lshlrev_b32 v14, 4, v9
                0x341E_1E85, // 2fa8 v_lshlrev_b32 v15, 5, v15
                0xBF80_0000, // 2fac s_nop 0x0000
                0x7E38_050E, // 2fb0 v_readfirstlane_b32 s28, v14
                0x7DA4_1C1C, // 2fb4 v_cmpx_eq_u32 exec, s28, v14
                0xF408_0F07, // 2fb8 s_load_dwordx4 s[60:63], s[14:15], s28
                0x3800_0000, // 2fbc
                0xBE9C_047E, // 2fc0 s_mov_b64 s[28:29], exec
                0xBEA0_047E, // 2fc4 s_mov_b64 s[32:33], exec
                0x7E48_050F, // 2fc8 v_readfirstlane_b32 s36, v15
                0x7DA4_1E24, // 2fcc v_cmpx_eq_u32 exec, s36, v15
                0xF40C_0D31, // 2fd0 s_load_dwordx8 s[52:59], s[98:99], s36
                0x4800_0000, // 2fd4
                0xBF8C_C07F, // 2fd8 s_waitcnt lgkmcnt(0)
                0xBF80_0000, // 2fdc s_nop 0x0000
                0xBF80_0000, // 2fe0 s_nop 0x0000
                0xBF80_0000, // 2fe4 s_nop 0x0000
                0xF080_010A, // 2fe8 image_sample v9, [v26,v27], s[52:59], s[60:63] dim:SQ_RSRC_IMG_2D
                0x01ED_091A, // 2fec
                0x0000_001B, // 2ff0
                0xBEA0_3A20, // 2ff4 s_andn2_wrexec_b64 s[32:33], s[32:33]
                0xBF89_FFF3, // 2ff8 s_cbranch_execnz label_2FC8
                0xBF80_0000, // 2ffc s_nop 0x0000
                0xBEFE_041C, // 3000 s_mov_b64 exec, s[28:29]
                0xBE98_3A18, // 3004 s_andn2_wrexec_b64 s[24:25], s[24:25]
                0xBF89_FFE9, // 3008 s_cbranch_execnz label_2FB0
                0xBEFE_0414, // 300c s_mov_b64 exec, s[20:21]
                0xF430_112A, // 3010 s_buffer_load_dwordx16 s[68:83], s[84:87], s88
                0xB000_0000, // 3014
                0x7E1C_021A, // 3018 v_mov_b32 v14, s26
                0xF430_0D2A, // 301c s_buffer_load_dwordx16 s[52:67], s[84:87], s92
                0xB800_0000, // 3020
                0xBE94_047E, // 3024 s_mov_b64 s[20:21], exec
                0xBE98_047E, // 3028 s_mov_b64 s[24:25], exec
                0x021C_1C16, // 302c v_cndmask_b32 v14, s22, v14, vcc
                0xD501_000E, // 3030 v_cndmask_b32 v14, v14, s30, s[2:3]
                0x0008_3D0E, // 3034
                0xD501_000E, // 3038 v_cndmask_b32 v14, v14, s34, s[4:5]
                0x0010_450E, // 303c
                0xBF8C_C07F, // 3040 s_waitcnt lgkmcnt(0)
                0x7E1E_024A, // 3044 v_mov_b32 v15, s74
                0xD501_000E, // 3048 v_cndmask_b32 v14, v14, s54, s[6:7]
                0x0018_6D0E, // 304c
                0x021E_1E46, // 3050 v_cndmask_b32 v15, s70, v15, vcc
                0xD501_000E, // 3054 v_cndmask_b32 v14, v14, s58, s[18:19]
                0x0048_750E, // 3058
                0xD501_000F, // 305c v_cndmask_b32 v15, v15, s78, s[2:3]
                0x0008_9D0F, // 3060
                0xD501_000E, // 3064 v_cndmask_b32 v14, v14, s62, s[12:13]
                0x0030_7D0E, // 3068
                0xD501_000F, // 306c v_cndmask_b32 v15, v15, s82, s[4:5]
                0x0010_A50F, // 3070
                0xD501_000E, // 3074 v_cndmask_b32 v14, v14, s66, s[16:17]
                0x0040_850E, // 3078
                0xD501_000F, // 307c v_cndmask_b32 v15, v15, s38, s[6:7]
                0x0018_4D0F, // 3080
                0xD501_000F, // 3084 v_cndmask_b32 v15, v15, s42, s[18:19]
                0x0048_550F, // 3088
                0xD501_000F, // 308c v_cndmask_b32 v15, v15, s46, s[12:13]
                0x0030_5D0F, // 3090
                0xD501_0010, // 3094 v_cndmask_b32 v16, v15, s50, s[16:17]
                0x0040_650F, // 3098
                0x341E_1C84, // 309c v_lshlrev_b32 v15, 4, v14
                0x3420_2085, // 30a0 v_lshlrev_b32 v16, 5, v16
                0xBF80_0000, // 30a4 s_nop 0x0000
                0x7E2C_050F, // 30a8 v_readfirstlane_b32 s22, v15
                0x7DA4_1E16, // 30ac v_cmpx_eq_u32 exec, s22, v15
                0xF408_1707, // 30b0 s_load_dwordx4 s[92:95], s[14:15], s22
                0x2C00_0000, // 30b4
                0xBE9C_047E, // 30b8 s_mov_b64 s[28:29], exec
                0xBEA0_047E, // 30bc s_mov_b64 s[32:33], exec
                0x7E2C_0510, // 30c0 v_readfirstlane_b32 s22, v16
                0x7DA4_2016, // 30c4 v_cmpx_eq_u32 exec, s22, v16
                0xF40C_1531, // 30c8 s_load_dwordx8 s[84:91], s[98:99], s22
                0x2C00_0000, // 30cc
                0xBF8C_C07F, // 30d0 s_waitcnt lgkmcnt(0)
                0xBF80_0000, // 30d4 s_nop 0x0000
                0xBF80_0000, // 30d8 s_nop 0x0000
                0xBF80_0000, // 30dc s_nop 0x0000
                0xF080_0108, // 30e0 image_sample v14, v[12:13], s[84:91], s[92:95] dim:SQ_RSRC_IMG_2D
                0x02F5_0E0C, // 30e4
                0xBEA0_3A20, // 30e8 s_andn2_wrexec_b64 s[32:33], s[32:33]
                0xBF89_FFF4, // 30ec s_cbranch_execnz label_30C0
                0xBEFE_041C, // 30f0 s_mov_b64 exec, s[28:29]
                0xBE98_3A18, // 30f4 s_andn2_wrexec_b64 s[24:25], s[24:25]
                0xBF89_FFEB, // 30f8 s_cbranch_execnz label_30A8
                0xBEFE_0414, // 30fc s_mov_b64 exec, s[20:21]
                0x7E18_021B, // 3100 v_mov_b32 v12, s27
                0x7E1A_024B, // 3104 v_mov_b32 v13, s75
                0xBEDE_0400, // 3108 s_mov_b64 s[94:95], s[0:1]
                0x0218_1817, // 310c v_cndmask_b32 v12, s23, v12, vcc
                0x021A_1A47, // 3110 v_cndmask_b32 v13, s71, v13, vcc
                0xD501_000C, // 3114 v_cndmask_b32 v12, v12, s31, s[2:3]
                0x0008_3F0C, // 3118
                0xD501_000D, // 311c v_cndmask_b32 v13, v13, s79, s[2:3]
                0x0008_9F0D, // 3120
                0xBE82_047E, // 3124 s_mov_b64 s[2:3], exec
                0xD501_000C, // 3128 v_cndmask_b32 v12, v12, s35, s[4:5]
                0x0010_470C, // 312c
                0xD501_000D, // 3130 v_cndmask_b32 v13, v13, s83, s[4:5]
                0x0010_A70D, // 3134
                0xD501_000C, // 3138 v_cndmask_b32 v12, v12, s55, s[6:7]
                0x0018_6F0C, // 313c
                0xD501_000D, // 3140 v_cndmask_b32 v13, v13, s39, s[6:7]
                0x0018_4F0D, // 3144
                0xD501_000C, // 3148 v_cndmask_b32 v12, v12, s59, s[18:19]
                0x0048_770C, // 314c
                0xD501_000D, // 3150 v_cndmask_b32 v13, v13, s43, s[18:19]
                0x0048_570D, // 3154
                0xD501_000C, // 3158 v_cndmask_b32 v12, v12, s63, s[12:13]
                0x0030_7F0C, // 315c
                0xD501_000D, // 3160 v_cndmask_b32 v13, v13, s47, s[12:13]
                0x0030_5F0D, // 3164
                0xBE8C_047E, // 3168 s_mov_b64 s[12:13], exec
                0xD501_000C, // 316c v_cndmask_b32 v12, v12, s67, s[16:17]
                0x0040_870C, // 3170
                0xD501_000F, // 3174 v_cndmask_b32 v15, v13, s51, s[16:17]
                0x0040_670D, // 3178
                0x341A_1884, // 317c v_lshlrev_b32 v13, 4, v12
                0x341E_1E85, // 3180 v_lshlrev_b32 v15, 5, v15
                0xD760_003B, // 3184 v_readlane_b32 s59, v56, 5 (3 in the title's code)
                0x0001_0B38, // 3188
        ],
    },
    // CS_TV_Tiled (transmission volumetrics for water): thread groups of 8x8, one console
    // wave; v0, v1 the thread's x and y in the tile. The lanes taken out of EXEC on the way in
    // (outside the image at 0x94; the dry pixels at 0x128, by the test of the two gathers at
    // 0x118 with s6, which store nothing; and at 0x1f0 the lanes whose four texels picked at
    // 0x130-0x148 are all zero, which have stored their defaults at 0x1d4-0x1e4) are never put
    // back but for the wave sums of 0x570-0x6f0, which touch no LDS; each of those
    // `s_cbranch_execz` goes to the `s_endpgm` at 0x3834. So
    // from 0x1f0 (`s_andn2_b64 exec`) EXEC holds the tile's water lanes, or a part of them, at
    // every LDS access below. The tile's shared words: at 0x21c-0x238 thread 0 alone
    // (`v_or_b32 v19, v1, v0`, `v_cmpx_eq_u32 exec, 0, v19` at 0x224, EXEC put back from
    // s[10:11] at 0x238) writes LDS[0] = 0 and LDS[4] = -1 (`ds_write2_b32` at 0x230): the
    // identities of the `ds_max_u32` into LDS[0] at 0x440 and the `ds_min_u32` into LDS[4] at
    // 0x408, whose values are the f16 of a depth over the lane's y and x bytes (0x39c,
    // 0x3ec-0x3fc, 0x434-0x43c). The `ds_read2_b32` at 0x4c4 reads both words back, and
    // 0x4fc-0x530 pick the max lane and the min lane by those coordinate bytes. Nothing else
    // in the program touches LDS.
    //
    // When thread 0 of a tile is a dry pixel and other lanes are water, nothing writes the two
    // words: the min, the max and the two lanes picked from them come from whatever the memory
    // held, which on the host is undefined (a group's shared memory starts with no value). The
    // replacement is the `v_cmpx` at 0x224, so that every water lane writes the same two
    // constants to the same two dwords: the title's initial values in every tile that goes on
    // to use them, since EXEC at 0x408, 0x440 and 0x4c4 is a part of EXEC at 0x230. Nothing
    // between 0x224 and 0x238 reads EXEC but the store, v19 and v20 are written again at 0x24c
    // and 0x254 before any read, and the `v_cmpx` writes no other register. Where thread 0 is
    // water the words get the values they got before. On the console the code is as valid and
    // gives the same words.
    // The program 5dc3b25986622949 (the first 16 hex digits of its container's BLAKE3).
    Code {
        len: 14528,
        fnv: 0xdd96_a4a9_16a1_62b7,
        from: 0x224,
        to: 0x228,
        every_host: true,
        words: &[
            0xBF80_0000, // 224 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    // TV_Tiled_LocalLights 6f225b641c5b0708: the same tile and the same words as
    // CS_TV_Tiled 5dc3b25986622949 above. EXEC holds the water lanes from 0x200
    // (`s_andn2_b64 exec`; the lanes taken out on the way in are put back only for the wave
    // sums of 0x580-0x700, which touch no LDS, and their `s_cbranch_execz` go to the
    // `s_endpgm` at 0x5794); thread 0 alone (`v_cmpx_eq_u32 exec, 0, v19` at 0x238, EXEC put
    // back at 0x24c) writes LDS[0] = 0 and LDS[4] = -1 (0x244); `ds_min_u32` at 0x41c,
    // `ds_max_u32` at 0x454, `ds_read2_b32` at 0x4e4, the lanes picked by the coordinate bytes
    // from 0x520. The replacement is the `v_cmpx` at 0x238, for the same reason; v19 and v20
    // are written again at 0x260 and 0x268.
    Code {
        len: 22592,
        fnv: 0x8ea4_3934_218a_8a8f,
        from: 0x238,
        to: 0x23c,
        every_host: true,
        words: &[
            0xBF80_0000, // 238 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    // TV_Tiled_LocalLights 6f225b641c5b0708 again (a second stretch of the same code): the loop
    // over the light bits of one word, 0x3038-0x48bc, inside the loop over the words
    // 0x2f50-0x48c4 ([`WHOLE`]). On entry s0 is the word's bits in range (0x301c: the
    // exchanged first-lane read at 0x3018 ANDed with the wave OR at 0x2fe4), and the compiler
    // carries the bits still to visit through a VGPR: `v_mov_b32 v105, s0` (0x3030) or
    // `v_mov_b32 v105, s6` (0x3038, s6 = s89 ^ s88 from 0x48b4) and back with
    // `v_readfirstlane_b32 s88, v105` (0x3040). The loop ends when one bit is left
    // (`s_cmp_eq_u32 s88, s89`, 0x48b8; s89 = 1 << ff1(s88), 0x3048-0x3050), after at most 32
    // rounds. EXEC at 0x3030 and 0x3038 is the lanes of the region at 0x2ea4 (none taken out
    // until 0x3058; 0x48b0 puts back EXEC of 0x3044), never empty there, so the console's s88
    // is s0, then s6: scalars of the wave. On a host of 32-lane waves the read at 0x3040 stands
    // where not every lane runs and is the host wave's own first lane; a host wave with no lane
    // of the region (the other one has them, or the region's lanes skip at 0x3028 when s0 is 0
    // while the others go round) reads a thread whose v105 the v_movs never wrote. Its s88
    // then never changes, and unless that stale number has one bit set the loop goes to the
    // iteration limit and the wave leaves the program before its stores at 0x5774-0x578c.
    // The replacement moves the scalar itself: s_mov_b32 s88, s0 and s88, s6 in place of the
    // two v_movs, and no read at 0x3040. v105 is written again at 0x3054 under the same EXEC
    // before any other read (0x3058; 0x4880 on), so no lane's v105 changes for anything that
    // reads it. On the console the code gives the same s88.
    Code {
        len: 22592,
        fnv: 0x8ea4_3934_218a_8a8f,
        from: 0x3030,
        to: 0x3044,
        every_host: false,
        words: &[
            0xBED8_0300, // 3030 s_mov_b32 s88, s0 (v_mov_b32 v105, s0 in the title's code)
            0xBF82_0002, // 3034 s_branch 2 (to 0x3040, as in the title's code)
            0xBED8_0306, // 3038 s_mov_b32 s88, s6 (v_mov_b32 v105, s6)
            // 303c s_nop 0; 3040 s_nop 0 (v_readfirstlane_b32 s88, v105)
        ],
    },
    // CS_TransmissionVolumetrics 6871d6e4b3ac9a10, the transmission volumetrics for water
    // run over the whole half-size image (8x8 groups, one console wave, group ids x and y
    // from s7 and s8), where CS_TV_Tiled 5dc3b25986622949 runs over a tile list: the title
    // dispatches it directly at ceil(W/8) x ceil(H/8) of the half-size image (140x79 at a
    // render size of 2227x1252). Each lane gathers two depths at 0xc0
    // and 0xc8: table +0x160 (the water depth) and +0x100 (a 1x1 fallback texture in the
    // runs looked at). At 0x100 the lanes whose first gather is all zero branch to 0x108; of them those
    // whose second is all zero too store their defaults at 0x178-0x180 and leave, the rest
    // run the first copy of the body (0x194 to 0x587c); the other lanes, those with water,
    // run the second copy (from 0x5880, EXEC from `s_andn2_b64 exec, s[80:81]`). The two
    // copies are the same code. Each begins as CS_TV_Tiled's tile does: thread 0 alone
    // (`v_or_b32 v20, v1, v0`, `v_cmpx_eq_u32 exec, 0, v20`, EXEC put back from s[14:15]
    // after the store) writes LDS[0] = 0 and LDS[4] = -1 (`ds_write2_b32`, 0x1cc and
    // 0x58c4), the identities of the `ds_min_u32` into LDS[4] (0x3c0, 0x5ac0) and the
    // `ds_max_u32` into LDS[0] (0x414, 0x5b18), and the `ds_read2_b32` (0x4b4, 0x5ba8)
    // reads both back to pick the group's min and max lanes. Nothing else touches LDS.
    //
    // A group whose thread 0 is a dry pixel and whose other lanes are water runs the second
    // copy with nothing having written the two words: the min, the max and the lanes picked
    // come from undefined memory, and the group's texels of the transmission data are
    // wrong (CS_Transmission cad2edef5ecea3ba then finds no weight at its taps and writes
    // black 16x16 blocks of render pixels along the waterline). The replacement is each
    // `v_cmpx`, as for CS_TV_Tiled: every lane of the copy writes the same two constants
    // to the same two dwords before its `ds_min`/`ds_max`, since EXEC at those is a part of
    // EXEC at the store. The first copy has no lanes where the second gather reads a zero
    // texture, so no group runs both copies and inherits words from the other; where thread
    // 0 runs the copy the words are those it wrote before. v19 and v20 are written again
    // before any read (0x1d8 and 0x1e0; 0x5934 and 0x5a88), the `v_cmpx` writes no other
    // register, and nothing between it and the EXEC restore reads EXEC but the store.
    Code {
        len: 44800,
        fnv: 0x19f9_5310_bb6c_3a94,
        from: 0x1c0,
        to: 0x1c4,
        every_host: true,
        words: &[
            0xBF80_0000, // 1c0 s_nop 0 (v_cmpx_eq_u32 exec, 0, v20 in the title's code)
        ],
    },
    // CS_TransmissionVolumetrics 6871d6e4b3ac9a10 again: the second copy's thread 0 store.
    Code {
        len: 44800,
        fnv: 0x19f9_5310_bb6c_3a94,
        from: 0x58b8,
        to: 0x58bc,
        every_host: true,
        words: &[
            0xBF80_0000, // 58b8 s_nop 0 (v_cmpx_eq_u32 exec, 0, v20 in the title's code)
        ],
    },
    // CS_TransmissionVolumetrics_VolumePortalsOnly a10179ab7eda0dc3: the same program with
    // the same two copies and the same words (first copy `v_cmpx_eq_u32 exec, 0, v19` at
    // 0x1c0 before the `ds_write2_b32` at 0x1cc, v19 and v20 written again at 0x1e0 and
    // 0x1e8; second copy from 0x5714, the `v_cmpx` at 0x5728 before the store at 0x5734, v19
    // and v20 written again at 0x5748 and 0x57b8). The replacement is each `v_cmpx`, for the
    // same reason.
    Code {
        len: 44032,
        fnv: 0x3167_8bb5_96b1_579e,
        from: 0x1c0,
        to: 0x1c4,
        every_host: true,
        words: &[
            0xBF80_0000, // 1c0 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    Code {
        len: 44032,
        fnv: 0x3167_8bb5_96b1_579e,
        from: 0x5728,
        to: 0x572c,
        every_host: true,
        words: &[
            0xBF80_0000, // 5728 s_nop 0 (v_cmpx_eq_u32 exec, 0, v19 in the title's code)
        ],
    },
    // VS_WaterResolveTiled_Variant 24abbd85477b8da6, the vertex program of the four water surface
    // draws (PS_ResolveDeferred_0..3): six vertices for each 128x128 block of the screen, the
    // block the vertex number / 6, two triangles that cover it. The corner comes from bits 1
    // and 0 of the vertex number, after `v_cndmask_b32 v0, v0, v7, vcc` at 0x1d8 adds 2 to it
    // (v7 = v0 + 2 at 0x1a4) for the vertices whose place in the block, v3 = v0 - 6 * block at
    // 0x1c8, is above 2 (`v_cmp_lt_u32 vcc, 2, v3` at 0x1cc): places 0..5 take the corners of
    // vertex numbers 0, 1, 2, 5, 6, 7 of the block's start, and the two triangles cover the
    // block. The translation rebuilds vcc at 0x1cc from the mask tests whose results vcc held
    // before (a chain of i1 selects over the block masks' bits and the user data flags, which
    // reduces to the compare wherever a lane reaches it), and the host runs it as if the compare
    // were false: in PIX's vertex outputs of a capture (frame at 2304x1296, the first of the four
    // draws, 1188 vertices) places 3..5 take the corners of numbers 3, 4, 5, the second triangle
    // of each block crosses the first, and half-blocks along a diagonal are never covered: the
    // water's stencil and colour have diamond and rectangle holes there.
    //
    // The replacement computes the same number without vcc: v3 = ((place + 1) >> 1) & 2 (2 for
    // places 3, 4, 5, 0 for 0, 1, 2) added to v0, with 6 * block as one `v_mul_u32_u24` (the
    // block is below 2^24) in place of the shift and `v_lshl_add_u32`, so that the stretch keeps
    // its length. The other instructions are the title's, in its order but the block product
    // before the second `v_rcp_f32` that reuses v4. vcc and v7 are read nowhere after 0x1d8, and
    // v3 and v4 are written again before any other read (0x1dc and 0x1d0).
    Code {
        len: 704,
        fnv: 0x38bf_6bf8_a176_2414,
        from: 0x1a4,
        to: 0x1dc,
        every_host: true,
        words: &[
            0x7E0A_540F, // 1a4 v_rcp_f32 v5, s15 (the title's at 0x1a8)
            0x7E02_0D01, // 1a8 v_cvt_f32_u32 v1, v1 (0x1ac)
            0x7E04_0D02, // 1ac v_cvt_f32_u32 v2, v2 (0x1b0)
            0x2C06_0682, // 1b0 v_lshrrev_b32 v3, 2, v3 (0x1b4): the block
            0x1608_0686, // 1b4 v_mul_u32_u24 v4, 6, v3 (0x1b8 and 0x1bc: 6 * block)
            0x4C06_0900, // 1b8 v_sub_nc_u32 v3, v0, v4 (0x1c8: the place in the block)
            0x7E08_540E, // 1bc v_rcp_f32 v4, s14 (0x1c4)
            0x4A06_0681, // 1c0 v_add_nc_u32 v3, 1, v3
            0x2C06_0681, // 1c4 v_lshrrev_b32 v3, 1, v3
            0x3606_0682, // 1c8 v_and_b32 v3, 2, v3
            0x4A00_0700, // 1cc v_add_nc_u32 v0, v0, v3 (0x1d8, without vcc and v7)
            0x0E08_08FF, // 1d0 v_mul_legacy_f32 v4, lit(0x43800000), v4 (0x1d0)
            0x4380_0000, // 1d4
            // 1d8 s_nop 0
        ],
    },
    // The diffuse GI's history, retuned (indirect_diffuse_lighting): each entry swaps one
    // literal of the console's code, the instruction left as it is, so the program translates as
    // before but for that value. Why each: the GI boils on foliage, whose depth and normals change
    // from frame to frame (wind, alpha test, the camera's jitter), and these tests then throw the
    // history away or clamp it to the frame's own noise.
    // - CS_TemporalResolve (the GI's last temporal pass): history is clamped to the 3x3 min/max of
    //   this frame with a strength of sat(8 |dz|/z), so 12.5% of depth change clamps fully; the
    //   gain becomes 2 (full at 50%).
    // - CS_SVGF_Temporal (the per-pixel rays' SVGF): a history tap is dropped past |dz|/z 0.125,
    //   now 0.2; the colour's blend floor 0.075 (about 13 frames) becomes 0.05 (about 20).
    // - CS_ScreenProbes_TemporalResolve, all six: a history probe whose normal is more than 41
    //   degrees off (N.N < 0.75) is dropped; now 60 degrees (0.5).
    // - CS_FinalGather, all sixteen: a probe's weight at a pixel is exp2(-500000 (d/z)^2) for its
    //   plane's distance d from the pixel, half at 0.14% of the depth; the gain becomes -50000
    //   (half at 0.45%), so a pixel of a leaf can take the probes of the leaves beside it.
    // Every entry is the instruction's literal dword (`from`), the old value in the comment.
    // CS_TemporalResolve_67f9cf5d: clamp gain on |dz|/z 8.0 -> 2.0
    Code { len: 1600, fnv: 0xbbcb_916d_8c75_ed19, from: 0x3e4, to: 0x3e8, every_host: true, words: &[0x4000_0000] }, // 0x41000000 at 0x3e4
    // CS_SVGF_Temporal_d8e91d7c: colour blend floor 0.075 -> 0.05; history tap rejected past |dz|/z 0.125 -> 0.2
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x45c, to: 0x460, every_host: true, words: &[0x3E4C_CCCD] }, // 0x3e000000 at 0x45c
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x4b4, to: 0x4b8, every_host: true, words: &[0x3E4C_CCCD] }, // 0x3e000000 at 0x4b4
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x674, to: 0x678, every_host: true, words: &[0x3E4C_CCCD] }, // 0x3e000000 at 0x674
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x794, to: 0x798, every_host: true, words: &[0x3D4C_CCCD] }, // 0x3d99999a at 0x794
    // CS_ScreenProbes_TemporalResolve_757be8ff: history probe rejected below N.N 0.75 -> 0.5
    Code { len: 10624, fnv: 0xa2cc_d477_f5b6_b3e5, from: 0x10f8, to: 0x10fc, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x10f8
    Code { len: 10624, fnv: 0xa2cc_d477_f5b6_b3e5, from: 0x1290, to: 0x1294, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x1290
    Code { len: 10624, fnv: 0xa2cc_d477_f5b6_b3e5, from: 0x142c, to: 0x1430, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x142c
    Code { len: 10624, fnv: 0xa2cc_d477_f5b6_b3e5, from: 0x15b8, to: 0x15bc, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x15b8
    // CS_ScreenProbes_TemporalResolve_CB_ReflectiveCaustics_a1c765aa: history probe rejected below N.N 0.75 -> 0.5
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x2394, to: 0x2398, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x2394
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x2538, to: 0x253c, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x2538
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x26e0, to: 0x26e4, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x26e0
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x2878, to: 0x287c, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x2878
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x3ff0, to: 0x3ff4, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x3ff0
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x4194, to: 0x4198, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x4194
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x433c, to: 0x4340, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x433c
    Code { len: 22144, fnv: 0xfbbd_54a6_8789_bfa1, from: 0x44d4, to: 0x44d8, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x44d4
    // CS_ScreenProbes_TemporalResolve_CB_a1c765aa: history probe rejected below N.N 0.75 -> 0.5
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x23a0, to: 0x23a4, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x23a0
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x2544, to: 0x2548, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x2544
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x26ec, to: 0x26f0, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x26ec
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x2884, to: 0x2888, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x2884
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x3e34, to: 0x3e38, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x3e34
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x3fd8, to: 0x3fdc, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x3fd8
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x4180, to: 0x4184, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x4180
    Code { len: 21696, fnv: 0x289a_67b0_863d_ef9f, from: 0x4318, to: 0x431c, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x4318
    // CS_ScreenProbes_TemporalResolve_ReflectiveCaustics_757be8ff: history probe rejected below N.N 0.75 -> 0.5
    Code { len: 11072, fnv: 0xc542_ef8b_020c_5b35, from: 0x1108, to: 0x110c, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x1108
    Code { len: 11072, fnv: 0xc542_ef8b_020c_5b35, from: 0x12a0, to: 0x12a4, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x12a0
    Code { len: 11072, fnv: 0xc542_ef8b_020c_5b35, from: 0x143c, to: 0x1440, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x143c
    Code { len: 11072, fnv: 0xc542_ef8b_020c_5b35, from: 0x15c8, to: 0x15cc, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x15c8
    // CS_ScreenProbes_TemporalResolve_ReflectiveCaustics_a911b49c: history probe rejected below N.N 0.75 -> 0.5
    Code { len: 7808, fnv: 0xe36f_ad00_adf6_e332, from: 0x840, to: 0x844, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x840
    Code { len: 7808, fnv: 0xe36f_ad00_adf6_e332, from: 0x9d8, to: 0x9dc, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x9d8
    Code { len: 7808, fnv: 0xe36f_ad00_adf6_e332, from: 0xb74, to: 0xb78, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0xb74
    Code { len: 7808, fnv: 0xe36f_ad00_adf6_e332, from: 0xd00, to: 0xd04, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0xd00
    // CS_ScreenProbes_TemporalResolve_a911b49c: history probe rejected below N.N 0.75 -> 0.5
    Code { len: 7424, fnv: 0xbe04_c28d_41a2_53f7, from: 0x830, to: 0x834, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x830
    Code { len: 7424, fnv: 0xbe04_c28d_41a2_53f7, from: 0x9c8, to: 0x9cc, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0x9c8
    Code { len: 7424, fnv: 0xbe04_c28d_41a2_53f7, from: 0xb64, to: 0xb68, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0xb64
    Code { len: 7424, fnv: 0xbe04_c28d_41a2_53f7, from: 0xcf0, to: 0xcf4, every_host: true, words: &[0x3F00_0000] }, // 0x3f400000 at 0xcf0
    // CS_FinalGather_0_0_0_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 9408, fnv: 0x3a7a_fca8_97b3_ba01, from: 0x9dc, to: 0x9e0, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9dc
    Code { len: 9408, fnv: 0x3a7a_fca8_97b3_ba01, from: 0xd98, to: 0xd9c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xd98
    Code { len: 9408, fnv: 0x3a7a_fca8_97b3_ba01, from: 0x1110, to: 0x1114, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1110
    // CS_FinalGather_0_0_0_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 10560, fnv: 0x2784_f783_1c5d_dadc, from: 0x9c8, to: 0x9cc, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9c8
    Code { len: 10560, fnv: 0x2784_f783_1c5d_dadc, from: 0xd80, to: 0xd84, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xd80
    Code { len: 10560, fnv: 0x2784_f783_1c5d_dadc, from: 0x10f4, to: 0x10f8, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x10f4
    // CS_FinalGather_0_0_1_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 9728, fnv: 0xae9b_cf4b_8b28_dfc4, from: 0x9e8, to: 0x9ec, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9e8
    Code { len: 9728, fnv: 0xae9b_cf4b_8b28_dfc4, from: 0xda0, to: 0xda4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xda0
    Code { len: 9728, fnv: 0xae9b_cf4b_8b28_dfc4, from: 0x1114, to: 0x1118, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1114
    // CS_FinalGather_0_0_1_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 10944, fnv: 0xc870_ff92_13cb_75e1, from: 0x9f0, to: 0x9f4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9f0
    Code { len: 10944, fnv: 0xc870_ff92_13cb_75e1, from: 0xda8, to: 0xdac, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xda8
    Code { len: 10944, fnv: 0xc870_ff92_13cb_75e1, from: 0x111c, to: 0x1120, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x111c
    // CS_FinalGather_0_1_0_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 10496, fnv: 0xfc9b_b845_c03e_e037, from: 0x9e8, to: 0x9ec, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9e8
    Code { len: 10496, fnv: 0xfc9b_b845_c03e_e037, from: 0xda0, to: 0xda4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xda0
    Code { len: 10496, fnv: 0xfc9b_b845_c03e_e037, from: 0x1114, to: 0x1118, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1114
    // CS_FinalGather_0_1_0_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 11712, fnv: 0xee5b_259c_b04f_ddfb, from: 0x9d0, to: 0x9d4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9d0
    Code { len: 11712, fnv: 0xee5b_259c_b04f_ddfb, from: 0xd88, to: 0xd8c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xd88
    Code { len: 11712, fnv: 0xee5b_259c_b04f_ddfb, from: 0x10fc, to: 0x1100, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x10fc
    // CS_FinalGather_0_1_1_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 10816, fnv: 0x638b_dce2_5f48_23f6, from: 0x9f0, to: 0x9f4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9f0
    Code { len: 10816, fnv: 0x638b_dce2_5f48_23f6, from: 0xda8, to: 0xdac, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xda8
    Code { len: 10816, fnv: 0x638b_dce2_5f48_23f6, from: 0x1120, to: 0x1124, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1120
    // CS_FinalGather_0_1_1_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 12032, fnv: 0xa1ab_917d_7c8f_ea9b, from: 0x9f8, to: 0x9fc, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x9f8
    Code { len: 12032, fnv: 0xa1ab_917d_7c8f_ea9b, from: 0xdb4, to: 0xdb8, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0xdb4
    Code { len: 12032, fnv: 0xa1ab_917d_7c8f_ea9b, from: 0x112c, to: 0x1130, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x112c
    // CS_FinalGather_1_0_0_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 12480, fnv: 0x27ae_f426_e2d8_0ded, from: 0x1360, to: 0x1364, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1360
    Code { len: 12480, fnv: 0x27ae_f426_e2d8_0ded, from: 0x1718, to: 0x171c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1718
    Code { len: 12480, fnv: 0x27ae_f426_e2d8_0ded, from: 0x1a8c, to: 0x1a90, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1a8c
    // CS_FinalGather_1_0_0_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 13696, fnv: 0x6df8_2ad8_d58c_436a, from: 0x1384, to: 0x1388, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1384
    Code { len: 13696, fnv: 0x6df8_2ad8_d58c_436a, from: 0x1748, to: 0x174c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1748
    Code { len: 13696, fnv: 0x6df8_2ad8_d58c_436a, from: 0x1ac0, to: 0x1ac4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1ac0
    // CS_FinalGather_1_0_1_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 12864, fnv: 0x525c_8959_51c1_ad5f, from: 0x138c, to: 0x1390, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x138c
    Code { len: 12864, fnv: 0x525c_8959_51c1_ad5f, from: 0x174c, to: 0x1750, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x174c
    Code { len: 12864, fnv: 0x525c_8959_51c1_ad5f, from: 0x1ac4, to: 0x1ac8, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1ac4
    // CS_FinalGather_1_0_1_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 14016, fnv: 0x96d4_7afe_5173_6b23, from: 0x1378, to: 0x137c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1378
    Code { len: 14016, fnv: 0x96d4_7afe_5173_6b23, from: 0x1730, to: 0x1734, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1730
    Code { len: 14016, fnv: 0x96d4_7afe_5173_6b23, from: 0x1aa8, to: 0x1aac, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1aa8
    // CS_FinalGather_1_1_0_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 13888, fnv: 0xddb4_18e1_38bb_adfb, from: 0x1404, to: 0x1408, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1404
    Code { len: 13888, fnv: 0xddb4_18e1_38bb_adfb, from: 0x17c8, to: 0x17cc, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x17c8
    Code { len: 13888, fnv: 0xddb4_18e1_38bb_adfb, from: 0x1b40, to: 0x1b44, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1b40
    // CS_FinalGather_1_1_0_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 15040, fnv: 0xcb34_1252_a146_2e36, from: 0x1400, to: 0x1404, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1400
    Code { len: 15040, fnv: 0xcb34_1252_a146_2e36, from: 0x17b8, to: 0x17bc, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x17b8
    Code { len: 15040, fnv: 0xcb34_1252_a146_2e36, from: 0x1b30, to: 0x1b34, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1b30
    // CS_FinalGather_1_1_1_0_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 14208, fnv: 0x7afd_b391_ad4c_18ce, from: 0x1420, to: 0x1424, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1420
    Code { len: 14208, fnv: 0x7afd_b391_ad4c_18ce, from: 0x17d8, to: 0x17dc, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x17d8
    Code { len: 14208, fnv: 0x7afd_b391_ad4c_18ce, from: 0x1b50, to: 0x1b54, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1b50
    // CS_FinalGather_1_1_1_1_a1d0fa7d: plane-distance gain -500000 -> -50000
    Code { len: 15360, fnv: 0x8512_46f2_3c76_9329, from: 0x1408, to: 0x140c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1408
    Code { len: 15360, fnv: 0x8512_46f2_3c76_9329, from: 0x17c0, to: 0x17c4, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x17c0
    Code { len: 15360, fnv: 0x8512_46f2_3c76_9329, from: 0x1b38, to: 0x1b3c, every_host: true, words: &[0xC743_5000] }, // 0xc8f42400 at 0x1b38
    // The stochastic reflections' history, retuned (sr_denoising, the opaque passes): one literal
    // an entry, as above. A reflection traced on a quarter of the pixels a frame lives on its
    // history, and on foliage (normals and depth that move from frame to frame) that history is
    // thrown away by these tests:
    // - CS_TemporalResolve1/2 (the hit-distance reprojection): a history tap weighs
    //   sat((N.N' - 0.99) 100), nothing past 8 degrees; now sat((N.N' - 0.95) 20), nothing past 18
    //   (most of it to about 7);
    // - CS_TemporalResolve1 and CS_TemporalResolveOpaque, Opaque2 and _FrameStatistics (their
    //   motion-vector and virtual-point taps): a tap weighs sat(1 - 6.667 |dz|/z), nothing past 15%
    //   of depth; now sat(1 - 4 |dz|/z), nothing past 25%.
    // CS_TemporalResolve1_Opaque_f60c8f41: depth test gain 6.667 -> 4 (cutoff 15% -> 25%); normal test gain 100 -> 20; normal test offset -0.99 -> -0.95
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0xd00, to: 0xd04, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0xd00
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0xf50, to: 0xf54, every_host: true, words: &[0xBF73_3333] }, // 0xbf7d70a4 at 0xf50
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0xf64, to: 0xf68, every_host: true, words: &[0x41A0_0000] }, // 0x42c8000d at 0xf64
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x1108, to: 0x110c, every_host: true, words: &[0xBF73_3333] }, // 0xbf7d70a4 at 0x1108
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x1118, to: 0x111c, every_host: true, words: &[0x41A0_0000] }, // 0x42c8000d at 0x1118
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x1554, to: 0x1558, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0x1554
    // CS_TemporalResolve1_Opaque_FrameStatistics_f60c8f41: depth test gain 6.667 -> 4 (cutoff 15% -> 25%); normal test gain 100 -> 20; normal test offset -0.99 -> -0.95
    Code { len: 8512, fnv: 0x7e3c_ed6b_269c_dc97, from: 0xd9c, to: 0xda0, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0xd9c
    Code { len: 8512, fnv: 0x7e3c_ed6b_269c_dc97, from: 0x103c, to: 0x1040, every_host: true, words: &[0xBF73_3333] }, // 0xbf7d70a4 at 0x103c
    Code { len: 8512, fnv: 0x7e3c_ed6b_269c_dc97, from: 0x104c, to: 0x1050, every_host: true, words: &[0x41A0_0000] }, // 0x42c8000d at 0x104c
    Code { len: 8512, fnv: 0x7e3c_ed6b_269c_dc97, from: 0x11f4, to: 0x11f8, every_host: true, words: &[0xBF73_3333] }, // 0xbf7d70a4 at 0x11f4
    Code { len: 8512, fnv: 0x7e3c_ed6b_269c_dc97, from: 0x1204, to: 0x1208, every_host: true, words: &[0x41A0_0000] }, // 0x42c8000d at 0x1204
    Code { len: 8512, fnv: 0x7e3c_ed6b_269c_dc97, from: 0x17c4, to: 0x17c8, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0x17c4
    // CS_TemporalResolve2_Opaque_FrameStatistics_357e0818: normal test gain 100 -> 20; normal test offset -0.99 -> -0.95
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1ae8, to: 0x1aec, every_host: true, words: &[0xBF73_3333] }, // 0xbf7d70a4 at 0x1ae8
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1afc, to: 0x1b00, every_host: true, words: &[0x41A0_0000] }, // 0x42c8000d at 0x1afc
    // CS_TemporalResolveOpaque_6297ed0c: depth test gain 6.667 -> 4 (cutoff 15% -> 25%)
    Code { len: 6144, fnv: 0xc995_f295_c839_d71f, from: 0x11d0, to: 0x11d4, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0x11d0
    // CS_TemporalResolveOpaque2_6297ed0c: depth test gain 6.667 -> 4 (cutoff 15% -> 25%)
    Code { len: 7104, fnv: 0xc426_f4fa_b0c8_f833, from: 0xcd4, to: 0xcd8, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0xcd4
    Code { len: 7104, fnv: 0xc426_f4fa_b0c8_f833, from: 0x1238, to: 0x123c, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0x1238
    // CS_TemporalResolveOpaque_FrameStatistics_6297ed0c: depth test gain 6.667 -> 4 (cutoff 15% -> 25%)
    Code { len: 8768, fnv: 0xe827_beb1_db4e_c962, from: 0x1344, to: 0x1348, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0x1344
    Code { len: 8768, fnv: 0xe827_beb1_db4e_c962, from: 0x17b0, to: 0x17b4, every_host: true, words: &[0x4080_0000] }, // 0x40d55555 at 0x17b0
    // CS_GenerateRayCoords (022eb4531da1421b) emits a 2x2 block of fog
    // reconstruction tiles per group. The final group can extend one tile
    // past the visible grid on either axis. Padding must never take a slot
    // from either compacted list. Use the same dimensions as the list stride.
    // A 16384x16384 D3D12 fog image has at most 2048x2048 8x8 tiles,
    // so even two lists of width*height entries fit signed 32-bit indices.
    // Keep the last instruction at its original offset: the code is followed
    // by a PC-relative lookup table read during the preceding texture work.
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x708, to: 0x718,
        words: &[
            0xBF88_002A,              // s_cbranch_execz 0x7b4 (same exit, after the last barrier)
            0xF424_0318, 0xFA00_0B90, // s_buffer_load_dwordx2 s[12:13], s[48:51], 0xb90
            0xBF8C_C07F,              // s_waitcnt lgkmcnt(0)
        ],
    },
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x750, to: 0x75c,
        words: include!("fog_tile_bounds.rs"),
    },
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x76c, to: 0x780,
        words: &[
            0xD501_0002, 0x0011_0081, // v_cndmask_b32 v2, 1, 0, s4 (fold the list-select XOR)
            0xD76F_0000, 0x0415_2100, // v_lshl_or_b32 v0, v0, 16, v5 (pack x:y)
            0x7E02_0280,              // v_mov_b32 v1, 0 (unused output channel)
        ],
    },
    Code { len: 2240, fnv: 0x344d95a200f626b7, every_host: true, from: 0x798, to: 0x79c,
        words: &[0x9304_0D0C] }, // s_mul_i32 s4, s12, s13 (the list stride)
    // Denoiser fixes for motion and disocclusion (2026-12-09): the title's denoisers fall back to a
    // handful of raw rays where history is lost, which its blurry TAA hid and DLSS shows.
    //
    // CS_SVGF_Temporal_d8e91d7c (the per-pixel GI rays' SVGF), its three no-history paths: the
    // spatial fallback accumulates (w x)^2 and divides by (sum w)^2, a second moment never above the
    // mean squared, so every disoccluded pixel stores a variance of 0 and the a-trous passes' luminance
    // weight shuts for the next ~10 frames. Accumulated as w x^2 over sum w, the standard moment.
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0xac4, to: 0xac8, every_host: true, words: &[0x5628_451C] }, // v_fmac v20, v28, v28 -> v28, v34
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0xc94, to: 0xc98, every_host: true, words: &[0x5628_451C] }, // v_fmac v20, v28, v28 -> v28, v34
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0xcd8, to: 0xcdc, every_host: true, words: &[0x0E30_291D] }, // M2 x 1/(sum w)^2 (v28) -> x 1/sum w (v29)
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0xf14, to: 0xf18, every_host: true, words: &[0x561E_3D18] }, // v_fmac v15, v24, v24 -> v24, v30
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x10e4, to: 0x10e8, every_host: true, words: &[0x561E_3D18] }, // v_fmac v15, v24, v24 -> v24, v30
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x1128, to: 0x112c, every_host: true, words: &[0x0E08_1F17] }, // M2 x 1/(sum w)^2 (v4) -> x 1/sum w (v23)
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x135c, to: 0x1360, every_host: true, words: &[0x561E_3715] }, // v_fmac v15, v21, v21 -> v21, v27
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x152c, to: 0x1530, every_host: true, words: &[0x561E_3715] }, // v_fmac v15, v21, v21 -> v21, v27
    Code { len: 5696, fnv: 0xf47f_4eff_ff1b_21c5, from: 0x1570, to: 0x1574, every_host: true, words: &[0x0E08_1F12] }, // M2 x 1/(sum w)^2 (v4) -> x 1/sum w (v18)
    // CS_DenoiseShadowMask_113e2add (local lights' shadow mask, 5-tap plus): a tap past its 8x8 tile
    // reads the shadow of the right neighbour tile but tested the depth of the wrong one: the left tap
    // that of the tile to the right (tile dx +1), the up tap that of the tile below (row +8). Now the
    // left and upper tiles' depths, as the shadow values are.
    Code { len: 2304, fnv: 0xe147_4408_0d6f_27f6, from: 0x34c, to: 0x350, every_host: true, words: &[0x01A9_8314] }, // v_cndmask v17, v20, 1 -> -1
    Code { len: 2304, fnv: 0xe147_4408_0d6f_27f6, from: 0x6a8, to: 0x6ac, every_host: true, words: &[0x0321_0717] }, // v_lshl_add v15, v23, 3, 8 -> -8
    // CS_DenoiseSpatial_0e2554f4 (the HQ ray-traced sun shadow's spatial pass): its 8 Poisson taps
    // weigh flat (the widest blur) while the centre's history is at most 1 frame, by falloff weights
    // past it; now while at most 2 (the temporal pass's radius floor is in sun_shadow_tuning.hlsli).
    Code { len: 4864, fnv: 0x0c14_1219_9755_134e, from: 0x464, to: 0x468, every_host: true, words: &[0x7C02_04F4] }, // v_cmp_lt_f32 vcc, 1.0, v2 -> 2.0, v2
    // CS_ScreenSpaceBentCones_DisocclusionDilate_f45318ef: spreads the GI's reset-history mask 4 px
    // (a 9x9 filter) around moving and revealed edges, so a halo around cars and fences restarts from
    // one noisy frame; now 2 px (5x5): the loops run -2..2.
    Code { len: 1664, fnv: 0xd76e_f3cb_0aa1_970e, from: 0xa0, to: 0xa4, every_host: true, words: &[0xBE85_03C2] }, // s_mov_b32 s5, -4 -> -2
    Code { len: 1664, fnv: 0xd76e_f3cb_0aa1_970e, from: 0xd0, to: 0xd4, every_host: true, words: &[0xBE84_03C2] }, // s_mov_b32 s4, -4 -> -2
    Code { len: 1664, fnv: 0xd76e_f3cb_0aa1_970e, from: 0x348, to: 0x34c, every_host: true, words: &[0xBE85_03C2] }, // s_mov_b32 s5, -4 -> -2
    Code { len: 1664, fnv: 0xd76e_f3cb_0aa1_970e, from: 0x328, to: 0x32c, every_host: true, words: &[0xBF06_8304] }, // s_cmp_eq_u32 s4, 5 -> 3
    Code { len: 1664, fnv: 0xd76e_f3cb_0aa1_970e, from: 0x334, to: 0x338, every_host: true, words: &[0xBF06_8302] }, // s_cmp_eq_u32 s2, 5 -> 3
    Code { len: 1664, fnv: 0xd76e_f3cb_0aa1_970e, from: 0x5a0, to: 0x5a4, every_host: true, words: &[0xBF06_8305] }, // s_cmp_eq_u32 s5, 5 -> 3
    // CS_ScreenProbes_TemporalResolve_ReflectiveCaustics (a911b49c, 757be8ff): the dilated mask cuts
    // history as mask^4, now mask^2; a pixel that has history keeps at least 2 frames of it (was 1:
    // a lone fresh frame), while a revealed pixel's length is still its old one + 1.
    Code { len: 7808, fnv: 0xe36f_ad00_adf6_e332, from: 0x1014, to: 0x1018, every_host: true, words: &[0x7E30_0318] }, // v_mul_legacy_f32 v24, v24, v24 -> v_mov_b32 v24, v24 (mask^4 -> mask^2)
    Code { len: 7808, fnv: 0xe36f_ad00_adf6_e332, from: 0x1104, to: 0x1108, every_host: true, words: &[0x2030_30F4] }, // v_max_f32 v24, 1.0, v24 -> 2.0
    Code { len: 11072, fnv: 0xc542_ef8b_020c_5b35, from: 0x18c0, to: 0x18c4, every_host: true, words: &[0x7E50_0328] }, // v_mul_legacy_f32 v40, v40, v40 -> v_mov_b32 v40, v40 (mask^4 -> mask^2)
    Code { len: 11072, fnv: 0xc542_ef8b_020c_5b35, from: 0x19c0, to: 0x19c4, every_host: true, words: &[0x2034_34F4] }, // v_max_f32 v26, 1.0, v26 -> 2.0
    // Local lights' shadow mask: CS_GenerateShadowMasks_Checkerboard_NoHair_5e982407 traces half the
    // pixels, the half chosen by (x + y + frame) & 1, and copies the other half from the nearest-depth
    // traced neighbour, so the copied pixels swap every frame (crawl the title's TAA merged). The
    // phase is fixed (frame index 0). CS_DenoiseShadowMaskLDSPacked_113e2add's tap offset (2 or 3 by a
    // constant) is 4, to soften the fixed checkerboard's edges.
    Code { len: 35712, fnv: 0xb6e6_48d7_6401_6f9a, from: 0x88, to: 0x8c, every_host: true, words: &[0x4A08_2280] }, // v_add_nc_u32 v4, s0, v17 -> 0, v17 (checkerboard phase without the frame)
    Code { len: 3264, fnv: 0x35f4_6c1b_5a4e_f82f, from: 0x2dc, to: 0x2e0, every_host: true, words: &[0xBE95_0384] }, // s_xor_b32 s21, s16, 3 -> s_mov_b32 s21, 4
    // Sun shadows from the cascades (CS_ShadowRenderTiledCascades and its checkerboard CB variant,
    // both lighting copies): a 64x64 blue noise plus 0.618 x (frame & 63) rotates the PCF and blocker
    // kernels, dithers the cascade blend and the depth bias, jitters the contact-shadow march and
    // the half-res mask's upsample pattern every frame, with no history: the title's TAA averaged it.
    // The frame index is 0, so the noise is the same every frame (spatial blue noise only).
    Code { len: 32512, fnv: 0x9100_dd4c_7737_4d21, from: 0x12b4, to: 0x12b8, every_host: true, words: &[0x8702_8036] }, // s_and_b32 s2, s54, 63 -> 0
    Code { len: 32512, fnv: 0x9100_dd4c_7737_4d21, from: 0x493c, to: 0x4940, every_host: true, words: &[0x8702_8032] }, // s_and_b32 s2, s50, 63 -> 0
    Code { len: 32512, fnv: 0x9100_dd4c_7737_4d21, from: 0x2774, to: 0x2778, every_host: true, words: &[0x4A36_3680] }, // v_add_nc_u32 v27, s54, v27 -> 0, v27
    Code { len: 32512, fnv: 0x9100_dd4c_7737_4d21, from: 0x5dfc, to: 0x5e00, every_host: true, words: &[0x4A36_3680] }, // v_add_nc_u32 v27, s50, v27 -> 0, v27
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0x133c, to: 0x1340, every_host: true, words: &[0x8708_8058] }, // s_and_b32 s8, s88, 63 -> 0
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0x4f44, to: 0x4f48, every_host: true, words: &[0x8708_8058] }, // s_and_b32 s8, s88, 63 -> 0
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0x9bd8, to: 0x9bdc, every_host: true, words: &[0x8708_8058] }, // s_and_b32 s8, s88, 63 -> 0
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0xda38, to: 0xda3c, every_host: true, words: &[0x8708_8058] }, // s_and_b32 s8, s88, 63 -> 0
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0x2d8c, to: 0x2d90, every_host: true, words: &[0x4A54_5480] }, // v_add_nc_u32 v42, s88, v42 -> 0, v42
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0x6994, to: 0x6998, every_host: true, words: &[0x4A54_5480] }, // v_add_nc_u32 v42, s88, v42 -> 0, v42
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0xb530, to: 0xb534, every_host: true, words: &[0x4A44_4480] }, // v_add_nc_u32 v34, s88, v34 -> 0, v34
    Code { len: 71424, fnv: 0xd4ad_cd05_ee09_9342, from: 0xf37c, to: 0xf380, every_host: true, words: &[0x4A42_4280] }, // v_add_nc_u32 v33, s88, v33 -> 0, v33
    // Stochastic reflections (sr_denoising), the passes' trust in their history and their blur:
    // tracing is quarter-res (a ray per 2x2); a temporal resolve keeps history in proportion to
    // L = sat(2 - |history - mean| / (window x sigma)), the mean and sigma from a 5x5 quarter-res
    // neighbourhood weighted 1/(1 + 5 d^2) (about 2 rays), so they are noisy and history keeps being
    // rejected down to a floor of 0.25: a pixel is then 75% one ray. Here, in every resolve that has
    // them: neighbourhood weight 1/(1 + 2 d^2), the luminance window doubled, the floor 0.4.
    // The blurs (BilateralBlur*, SpatialFilter*) take at least 4 taps (were 2). BilateralBlur's
    // radius doubles while the pixel's history (TR2's metadata bits 10-12) is under 4 frames:
    // v_bfe_i32 takes bit 12 (-1 from 4 frames on) in place of the metadata's 0x7f mask (only its
    // byte 0 is read after it, and TR2 writes nothing above bit 6 there); shifted to the exponent
    // (in the v_nop's slot) and added to 1.0's bits it is 1.0 or 0.5, which the radius base s59
    // is multiplied by in place of the constant 0.5 (no ldexp: the translation has none). TR2 also restarts the blur's
    // strength at 0.5 after a reset (was 0.4).
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x894, to: 0x898, every_host: true, words: &[0x0000_4000] }, // TR2_Opaque_FrameStatistics: v_fma_f16 lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x964, to: 0x968, every_host: true, words: &[0x0000_4000] }, // TR2_Opaque_FrameStatistics: v_fma_f16 lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0xa34, to: 0xa38, every_host: true, words: &[0x0000_4000] }, // TR2_Opaque_FrameStatistics: v_fma_f16 lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0xb04, to: 0xb08, every_host: true, words: &[0x0000_4000] }, // TR2_Opaque_FrameStatistics: v_fma_f16 lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0xbd4, to: 0xbd8, every_host: true, words: &[0x0000_4000] }, // TR2_Opaque_FrameStatistics: v_fma_f16 lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1c04, to: 0x1c08, every_host: true, words: &[0x03D1_E91E] }, // TR2: v_fma_f16 v21, v30, 1.0, 1.0 -> 2.0, 2.0 (window)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1c0c, to: 0x1c10, every_host: true, words: &[0x03D9_ED1E] }, // TR2: v_fma_f16 v22, v30, 2.0, 2.0 -> 4.0, 4.0 (window)
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1c88, to: 0x1c8c, every_host: true, words: &[0x3ECC_CCCD] }, // TR2: history floor 0.25 -> 0.4
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1b7c, to: 0x1b80, every_host: true, words: &[0x3F00_0000] }, // TR2: blur strength after a reset 0.4 -> 0.5
    Code { len: 8512, fnv: 0x425f_4f8e_ab8c_7578, from: 0x1da4, to: 0x1da8, every_host: true, words: &[0x3F00_0000] }, // TR2: blur strength after a reset 0.4 -> 0.5
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0xae4, to: 0xae8, every_host: true, words: &[0x0000_4000] }, // TR1_Alpha: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0xc04, to: 0xc08, every_host: true, words: &[0x0000_4000] }, // TR1_Alpha: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0xd34, to: 0xd38, every_host: true, words: &[0x0000_4000] }, // TR1_Alpha: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0x1054, to: 0x1058, every_host: true, words: &[0x0000_4000] }, // TR1_Alpha: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0x1304, to: 0x1308, every_host: true, words: &[0x0000_4000] }, // TR1_Alpha: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0x2228, to: 0x222c, every_host: true, words: &[0x0E2A_1AF6] }, // TR1_Alpha: v_add_f32 v21, v13, v13 -> v_mul_legacy_f32 v21, 4.0, v13 (window)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0x2240, to: 0x2244, every_host: true, words: &[0x0419_EF0D] }, // TR1_Alpha: v_fma_f32 v6, v13, -2.0, abs(v6) -> -4.0 (window)
    Code { len: 9728, fnv: 0x4a91_3b36_d8c4_f41d, from: 0x227c, to: 0x2280, every_host: true, words: &[0x3ECC_CCCD] }, // TR1_Alpha: history floor 0.25 -> 0.4
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x794, to: 0x798, every_host: true, words: &[0x0000_4000] }, // TR1_Opaque: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x864, to: 0x868, every_host: true, words: &[0x0000_4000] }, // TR1_Opaque: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x934, to: 0x938, every_host: true, words: &[0x0000_4000] }, // TR1_Opaque: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0xa04, to: 0xa08, every_host: true, words: &[0x0000_4000] }, // TR1_Opaque: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0xad4, to: 0xad8, every_host: true, words: &[0x0000_4000] }, // TR1_Opaque: lit(0x4500) -> lit(0x4000) (5 -> 2)
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x18b8, to: 0x18bc, every_host: true, words: &[0x03D9_ED13] }, // TR1_Opaque: v_fma_f32 v19, v19, 2.0, 2.0 -> 4.0, 4.0 (window)
    Code { len: 7168, fnv: 0x1b47_fc62_14f0_1eab, from: 0x1918, to: 0x191c, every_host: true, words: &[0x3ECC_CCCD] }, // TR1_Opaque: history floor 0.25 -> 0.4
    Code { len: 2304, fnv: 0x6721_298c_9635_0f88, from: 0x150, to: 0x158, every_host: true, words: &[0xD549_0011, 0x0205_1902] }, // BilateralBlur: v_and_b32 v2, 0x7f, v2 -> v_bfe_i32 v17, v2, 12, 1
    Code { len: 2304, fnv: 0x6721_298c_9635_0f88, from: 0x1f0, to: 0x1f4, every_host: true, words: &[0x0618_18F7] }, // BilateralBlur: v_add_f32 v12, -2.0, v12 -> -4.0 (taps)
    Code { len: 2304, fnv: 0x6721_298c_9635_0f88, from: 0x1f8, to: 0x1fc, every_host: true, words: &[0x03DA_050C] }, // BilateralBlur: v_fma_f32 v2, v12, v2, 2.0 -> 4.0 (taps)
    Code { len: 2304, fnv: 0x6721_298c_9635_0f88, from: 0x1e4, to: 0x1e8, every_host: true, words: &[0x3422_2297] }, // BilateralBlur: v_nop -> v_lshlrev_b32 v17, 23, v17 (0 or 0xff800000)
    Code { len: 2304, fnv: 0x6721_298c_9635_0f88, from: 0x34c, to: 0x354, every_host: true, words: &[0x4A22_22F2, 0x0E12_223B] }, // BilateralBlur: v_mul_legacy_f32 v9, s59, 0.5 -> v_add_nc_u32 v17, 1.0, v17 (1.0 or 0.5); v_mul_legacy_f32 v9, s59, v17
    Code { len: 2368, fnv: 0x0f34_486e_de7f_43af, from: 0x204, to: 0x208, every_host: true, words: &[0x0618_18F7] }, // BilateralBlurAndUpdateHistory: v_add_f32 v12, -2.0, v12 -> -4.0 (taps)
    Code { len: 2368, fnv: 0x0f34_486e_de7f_43af, from: 0x20c, to: 0x210, every_host: true, words: &[0x03DA_050C] }, // BilateralBlurAndUpdateHistory: v_fma_f32 v2, v12, v2, 2.0 -> 4.0 (taps)
    Code { len: 5504, fnv: 0x5760_82ff_a6c8_171c, from: 0x6d8, to: 0x6dc, every_host: true, words: &[0x0001_EE00] }, // SpatialFilter_Std: v_add_f32 v41, s0, -2.0 -> -4.0 (taps)
    Code { len: 5504, fnv: 0x5760_82ff_a6c8_171c, from: 0x6ec, to: 0x6f0, every_host: true, words: &[0x03DA_3F29] }, // SpatialFilter_Std: v_fma 2.0 -> 4.0 (taps)
    Code { len: 14336, fnv: 0x0af3_8db4_05c5_9ec3, from: 0x2614, to: 0x2618, every_host: true, words: &[0x0001_EE00] }, // SpatialFilter: v_add_f32 s0, -2.0 -> -4.0 (taps)
    Code { len: 14336, fnv: 0x0af3_8db4_05c5_9ec3, from: 0x2650, to: 0x2654, every_host: true, words: &[0x03DA_2517] }, // SpatialFilter: v_fma 2.0 -> 4.0 (taps)
]
}
