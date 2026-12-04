/* emusen_core.h - the EmuSen core ABI, version 1.20.
 *
 * A core is a shared library exporting the functions below, C calling convention. The normative text is
 * EmuSen_CoreAPI.md in the EmuSen manual; this header is its machine-checked half, and where the two disagree the
 * page wins and the header is in error. Its facts are recorded in abi/v1/baseline.txt beside it, and CI fails a
 * change that removes or alters one (EmuSen_CoreAPI.md section 5).
 *
 * Everything here is @since 1.0 unless marked otherwise. Names: exports emusen_core_*, types emusen_*,
 * constants EMUSEN_*.
 *
 * Rules every export follows (section 6.0):
 *  - The library never calls the host. The host calls; the library returns.
 *  - A negative int32_t/int64_t return is a status (section 6.15); zero or more is success. A null machine
 *    always gives EMUSEN_NULL. Only abi_version and capabilities return unsigned values, and cannot fail.
 *  - Copy out: a call that fills a buffer takes (out, len) and returns the whole length; a null `out` asks
 *    only the length. No pointer into the core's memory is ever returned; the host owns every buffer, and a
 *    pointer passed in is valid for that call only, but for an image and its media files a host lends (BORROW).
 *  - A struct crossing the boundary begins with `size`, the bytes its allocator gave it. The callee reads and
 *    writes only the prefix both sides know, never `size` itself; a struct shorter than its 1.0 size is
 *    refused with EMUSEN_BAD_STRUCT. Fields are only appended, and a field's zero means "absent".
 *  - Enumerations are open: an unknown value is refused with EMUSEN_NOT_SUPPORTED, or ignored where this header
 *    says so; never undefined behaviour. A host skips event kinds and descriptor fields it does not know.
 *  - One thread at a time per machine; library-level calls are safe from any thread at any time.
 *  - Errors are values: no export unwinds, longjmps, raises a signal or calls exit.
 */
#ifndef EMUSEN_CORE_H
#define EMUSEN_CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define EMUSEN_CORE_ABI_MAJOR 1u
#define EMUSEN_CORE_ABI_MINOR 20u
#define EMUSEN_CORE_ABI_VERSION ((EMUSEN_CORE_ABI_MAJOR << 16) | EMUSEN_CORE_ABI_MINOR)

/* An opaque machine. Several may exist at once, from one library. */
typedef struct emusen_machine emusen_machine;

/* ---- Status codes (section 6.15). The bands are fixed for the life of major 1. ---------------- */
#define EMUSEN_NULL               (-1)   /* a null machine or required buffer */
#define EMUSEN_TRUNCATED          (-2)   /* a state ended early */
#define EMUSEN_FOREIGN            (-3)   /* not this core's state */
#define EMUSEN_STATE_VERSION      (-4)   /* a state version this core does not read */
#define EMUSEN_BAD_STRING         (-5)   /* a string length the state format refuses */
#define EMUSEN_BUFFER_TOO_SMALL   (-7)   /* the buffer is shorter than what must be written whole */
/* -6 and -8 are reserved. -9 .. -255 are the core's own; emusen_core_status_text names them. */
#define EMUSEN_CORE_BAND_FIRST    (-9)
#define EMUSEN_CORE_BAND_LAST     (-255)
#define EMUSEN_NOT_SUPPORTED      (-256) /* a capability not claimed, or an enumeration value not known */
#define EMUSEN_NO_SUCH_SPACE      (-257)
#define EMUSEN_READ_ONLY          (-258)
#define EMUSEN_UNKNOWN_SETTING    (-259) /* a key the schema does not have */
#define EMUSEN_BAD_SETTING        (-260) /* a value outside its domain, a malformed line, or a create key sent later */
#define EMUSEN_NO_SUCH_PORT       (-261)
#define EMUSEN_BAD_FILE           (-262)
#define EMUSEN_BAD_STRUCT         (-263) /* a struct or element size below its 1.0 size */
#define EMUSEN_BAD_IMAGE          (-264) /* the image refused, for a core without a finer code */
#define EMUSEN_LID_CLOSED         (-265) /* @since 1.1, MEDIA: media_insert while the drive's lid or tray is closed */
#define EMUSEN_WRONG_MEDIA        (-266) /* @since 1.1, MEDIA: state_load with another disc in the drive than the state's */
#define EMUSEN_NO_SUCH_DRIVE      (-267) /* @since 1.1, MEDIA: a drive machine info does not list */
#define EMUSEN_NOT_EXPECTED       (-268) /* @since 1.17, EXPECT: the library serves other bytes than the hash expected */
/* -269 .. -319 are the interface's, unassigned. -320 .. -383: a .NET exception reproduced by a port, -320 less
 * its kind (ports only). Below -383, reserved. */
#define EMUSEN_FAULT_BASE         (-320)

/* ---- Capability bits (section 6.1). Open: a host ignores bits it does not know. ------------ */
#define EMUSEN_CAP_RESET             (1ull << 0)   /* emusen_core_reset */
#define EMUSEN_CAP_PRESENT           (1ull << 1)   /* emusen_core_present, which the host must call (section 4.6) */
#define EMUSEN_CAP_SNAPSHOT          (1ull << 2)   /* state kind 1 */
#define EMUSEN_CAP_AXES              (1ull << 3)   /* emusen_core_set_axis */
#define EMUSEN_CAP_AUDIO_PEEK        (1ull << 4)   /* emusen_core_audio_peek */
#define EMUSEN_CAP_MUTES             (1ull << 5)   /* emusen_core_set_mutes */
#define EMUSEN_CAP_SETTINGS          (1ull << 6)   /* emusen_core_set_settings */
#define EMUSEN_CAP_PHASES            (1ull << 7)   /* emusen_core_phases */
#define EMUSEN_CAP_FRAME_SERIAL      (1ull << 8)   /* frame_info.serial moves only when the picture does */
#define EMUSEN_CAP_ROW_REPEAT        (1ull << 9)   /* frame_info.row_repeat may exceed 1 */
#define EMUSEN_CAP_BATTERY_DIRTY     (1ull << 10)  /* emusen_core_battery's flags track changes */
#define EMUSEN_CAP_ROM_PATCHES       (1ull << 11)  /* emusen_core_set_rom_patches */
#define EMUSEN_CAP_DEBUG             (1ull << 12)  /* the ten debug exports */
#define EMUSEN_CAP_DEBUG_STACK       (1ull << 13)  /* emusen_core_debug_set_stack */
#define EMUSEN_CAP_CHEAT_POKES       (1ull << 14)  /* emusen_core_set_cheat_pokes */
#define EMUSEN_CAP_SETTING_NOTES     (1ull << 15)  /* emusen_core_setting_notes */
#define EMUSEN_CAP_DEBUG_REGISTERS   (1ull << 16)  /* emusen_core_debug_registers */
#define EMUSEN_CAP_DEBUG_DISASSEMBLE (1ull << 17)  /* emusen_core_debug_disassemble */
#define EMUSEN_CAP_MEDIA             (1ull << 18)  /* @since 1.1: emusen_core_media_lid, emusen_core_media_insert */
#define EMUSEN_CAP_DEBUG_READS       (1ull << 19)  /* @since 1.2, with DEBUG: emusen_core_debug_reads, range kinds 2 and 3 */
#define EMUSEN_CAP_BORROW            (1ull << 20)  /* @since 1.3: the core keeps pointers into an image and media files lent to it */
#define EMUSEN_CAP_DEVICE_PICTURE    (1ull << 21)  /* @since 1.9: the core draws on a device the host lends, emusen_core_frame_device */
#define EMUSEN_CAP_RAW_PICTURE       (1ull << 22)  /* @since 1.10: emusen_core_raw_select, emusen_core_raw_info, emusen_core_raw_copy */
#define EMUSEN_CAP_TELEMETRY         (1ull << 23)  /* @since 1.13: emusen_core_telemetry, machine info's "telemetry" */
#define EMUSEN_CAP_PRESENCE          (1ull << 24)  /* @since 1.13: emusen_core_set_present */
#define EMUSEN_CAP_DEBUG_TRANSLATE   (1ull << 25)  /* @since 1.13, with DEBUG: emusen_core_debug_translate */
#define EMUSEN_CAP_IMAGE_PATH        (1ull << 26)  /* @since 1.16: the core reads its image through create's and media's image_path */
/* @since 1.18 (section 6.43): the core hands its picture on a ring of images the host lends across devices and
 * processes, emusen_core_ring_lend and emusen_core_frame_ring. */
#define EMUSEN_CAP_DEVICE_RING       (1ull << 27)
/* @since 1.17 (section 6.42): emusen_core_expect, which a host calls before any other export. */
#define EMUSEN_CAP_EXPECT               (1ull << 28)
/* @since 1.20, with DEBUG and DEBUG_REGISTERS: emusen_core_debug_set_register. */
#define EMUSEN_CAP_DEBUG_SET_REGISTER   (1ull << 29)
/* @since 1.20, with DEBUG and DEBUG_DISASSEMBLE: emusen_core_debug_disassemble_ex. */
#define EMUSEN_CAP_DEBUG_DISASSEMBLE_EX (1ull << 30)
/* @since 1.20, with DEBUG: emusen_core_debug_set_trace, emusen_core_debug_trace. */
#define EMUSEN_CAP_DEBUG_TRACE          (1ull << 31)
/* @since 1.20, with DEBUG: emusen_core_debug_set_events, emusen_core_debug_events, emusen_core_debug_raster, EMUSEN_STOP_SCANLINE/DOT. */
#define EMUSEN_CAP_DEBUG_EVENTS         (1ull << 32)
/* @since 1.20, with DEBUG: emusen_core_debug_set_cdl, emusen_core_debug_cdl_read, emusen_core_debug_cdl_write. */
#define EMUSEN_CAP_DEBUG_CDL            (1ull << 33)
/* Bits 34..47 are for later minors; 48..63 are never assigned, for a core's private use in tests. */

/* ---- Flags and small constants ------------------------------------------------------------------ */
#define EMUSEN_OPTION_SKIP_RENDERING 1u  /* set_options bit 0; every other bit is reserved and ignored */
#define EMUSEN_FRAME_WALKED          1u  /* frame_info.flags bit 0: the last present walked the picture */
/* @since 1.13 (section 6.37), frame_info.flags bit 1: a host applies no cheat of its own after this frame, and a core that
 * claims CHEAT_POKES applied none of its own at its end; the console's cheat devices hold off for it. */
#define EMUSEN_FRAME_CHEATS_HELD     2u
#define EMUSEN_BATTERY_CHANGED       1u  /* battery flags bit 0: changed since battery_saved */
#define EMUSEN_BATTERY_TRACKED       2u  /* battery flags bit 1: the core tracks changes (BATTERY_DIRTY) */
#define EMUSEN_FILE_BATTERY          0u  /* emusen_file.which of the battery save */
#define EMUSEN_NO_COMPARE            0xFFFFFFFFu /* a patch or poke with no compare value */
/* @since 1.1: emusen_file.which of an image set's first companion; the nth file a sheet names is MEDIA + n, and
 * the numbers below it stay the core's (EmuSen_CoreAPI_Extensions.md section 2.4). */
#define EMUSEN_FILE_MEDIA            65536u
/* @since 1.16: emusen_file.which of the first named battery file; the nth is NAMED + n, below MEDIA, so outside what
 * BORROW lends. Each carries emusen_file.name, a relative path the host stores it under (EmuSen_LibretroHost.md §2, E3). */
#define EMUSEN_FILE_NAMED            0x8000u
#define EMUSEN_MEDIA_RESTORE         1u  /* @since 1.1: emusen_media.flags, the drive set for a state about to load */
/* @since 1.3, BORROW (section 6.24). A host that sets LENT promises that the call's image and every file numbered
 * EMUSEN_FILE_MEDIA or above stay readable, unchanged and at the same addresses until emusen_core_free returns or a
 * media_insert on the drive holding that disc succeeds, so the core may keep pointers into them instead of copying.
 * Set only for a core that claims BORROW; without it, and for every other pointer of the call, the core copies what
 * it keeps. A call the core refuses lends nothing. */
#define EMUSEN_CREATE_LENT           1u  /* emusen_create_params.flags */
#define EMUSEN_MEDIA_LENT            2u  /* emusen_media.flags */
/* @since 1.7 (section 6.27): the host keeps every battery file machine info lists with kind "removable" apart from the
 * game, shared between games. A state_load of either kind then leaves each such file's contents as they stand and
 * raises no BATTERY_CHANGED of its own; how the machine learns of a card that differs from the state's copy is the
 * core's. Set only for a core whose info lists a removable file; a core that lists one honours it. */
#define EMUSEN_CREATE_SHARED_REMOVABLE 2u  /* emusen_create_params.flags */
/* @since 1.8 (section 6.28): the same for every battery file machine info lists with kind "console", memory inside the
 * console that every game shares: a state_load of either kind leaves each such file's contents as they stand and raises
 * no BATTERY_CHANGED of its own. Set only for a core whose info lists a console file; a core that lists one honours it. */
#define EMUSEN_CREATE_SHARED_CONSOLE 4u  /* emusen_create_params.flags */
/* @since 1.4: in EMUSEN_EVENT_MEDIA_SEEK's `a`, the call's image itself, which no emusen_file numbers. */
#define EMUSEN_FILE_IMAGE            0xFFFFFFFFu

/* Debug: the flags debug_set takes; coverage of processor n is bit (EMUSEN_DEBUG_COVERAGE + n), n < 24. */
#define EMUSEN_DEBUG_CALLS       1u
#define EMUSEN_DEBUG_WRITES      2u
#define EMUSEN_DEBUG_INTERRUPTS  4u
#define EMUSEN_DEBUG_EACH        8u
#define EMUSEN_DEBUG_PROFILING   16u
#define EMUSEN_DEBUG_COVERAGE    8u
#define EMUSEN_DEBUG_READS       32u  /* @since 1.2, DEBUG_READS: loads reported into the read ranges */
/* Debug: the kinds debug_set_ranges takes; any other kind is refused with EMUSEN_NOT_SUPPORTED. */
#define EMUSEN_RANGE_WATCH       0u   /* stores logged */
#define EMUSEN_RANGE_BREAK       1u   /* stores logged, and a stop in front of the next instruction */
#define EMUSEN_RANGE_READ_WATCH  2u   /* @since 1.2, DEBUG_READS: loads logged after they read */
#define EMUSEN_RANGE_READ_BREAK  3u   /* @since 1.2, DEBUG_READS: a stop in front of the load, nothing of it run */
/* Debug: why debug_run_frame stopped, as bits; zero is the frame's end. */
#define EMUSEN_STOP_BREAKPOINT   1u
#define EMUSEN_STOP_EACH         2u
#define EMUSEN_STOP_DEPTH        4u
#define EMUSEN_STOP_DATA         8u
#define EMUSEN_STOP_INTERRUPT    16u
#define EMUSEN_STOP_RING         32u  /* a log is full and must be drained */
#define EMUSEN_STOP_READ         64u  /* @since 1.2: the next instruction's load reads a byte in a READ_BREAK range */
#define EMUSEN_STOP_SCANLINE     128u /* @since 1.20, DEBUG_EVENTS: raster reached stop_scanline; detail is (scanline<<32)|dot */
#define EMUSEN_STOP_DOT          256u /* @since 1.20, DEBUG_EVENTS: raster reached stop_dot; detail is (scanline<<32)|dot */
/* Debug: the flags debug_run_frame takes. */
#define EMUSEN_RUN_UNCHECKED     1u   /* the first instruction is not checked against the tables */
#define EMUSEN_RUN_CONTINUE      2u   /* the frame a stop left open, its budget kept */
/* Debug: the kind word of a call-log entry. */
#define EMUSEN_CALL_RETURN       0u
#define EMUSEN_CALL_CALL         1u
#define EMUSEN_CALL_IRQ          2u
#define EMUSEN_CALL_NMI          3u
#define EMUSEN_CALL_BRK          4u
#define EMUSEN_CALL_COP          5u

/* @since 1.20, DEBUG_DISASSEMBLE_EX: decoder mode overrides; 0 uses live CPU flags; unknown bits return EMUSEN_NOT_SUPPORTED. */
#define EMUSEN_DISASM_AUTO       0u
#define EMUSEN_DISASM_M8         1u   /* 65816 accumulator 8-bit (M=1) */
#define EMUSEN_DISASM_M16        2u   /* 65816 accumulator 16-bit (M=0) */
#define EMUSEN_DISASM_X8         4u   /* 65816 index 8-bit (X=1) */
#define EMUSEN_DISASM_X16        8u   /* 65816 index 16-bit (X=0) */
#define EMUSEN_DISASM_EMU        16u  /* 65816 6502 emulation mode (E=1) */
#define EMUSEN_DISASM_ARM        32u  /* ARM 32-bit state */
#define EMUSEN_DISASM_THUMB      64u  /* ARM Thumb 16-bit state */
#define EMUSEN_DISASM_MIPS64     128u /* MIPS III/IV 64-bit width decode */

/* @since 1.20, DEBUG_TRACE: flags for emusen_core_debug_set_trace and emusen_trace_record.flags. */
#define EMUSEN_TRACE_CFG_CLEAR     1u   /* clear buffered trace records before applying processor_mask */
#define EMUSEN_TRACE_CFG_MEMORY    2u   /* populate mem_addr, mem_value and mem_space when an instruction touches memory */
#define EMUSEN_TRACE_CFG_REGISTERS 4u   /* populate reg_count, reg_indices and regs snapshot before execution */

#define EMUSEN_TRACE_REC_MEM_READ     1u   /* mem_addr/mem_value hold a load */
#define EMUSEN_TRACE_REC_MEM_WRITE    2u   /* mem_addr/mem_value hold a store */
#define EMUSEN_TRACE_REC_MEM_16       4u   /* 16-bit memory access (8-bit when 16/32/64 all clear) */
#define EMUSEN_TRACE_REC_MEM_32       8u   /* 32-bit memory access */
#define EMUSEN_TRACE_REC_MEM_64       16u  /* 64-bit memory access */
#define EMUSEN_TRACE_REC_BRANCH_TAKEN 32u  /* conditional or unconditional control transfer taken */
#define EMUSEN_TRACE_REC_CALL         64u  /* subroutine call instruction */
#define EMUSEN_TRACE_REC_RETURN       128u /* subroutine/exception return instruction */
#define EMUSEN_TRACE_REC_INTERRUPT    256u /* hardware interrupt or trap entry */

/* @since 1.20, DEBUG_EVENTS: categories, buffer selector, sentinels and flags. */
#define EMUSEN_HW_EVENT_PPU_WRITE     1u
#define EMUSEN_HW_EVENT_PPU_READ      2u
#define EMUSEN_HW_EVENT_VRAM_WRITE    4u
#define EMUSEN_HW_EVENT_PALETTE_WRITE 8u
#define EMUSEN_HW_EVENT_OAM_WRITE     16u
#define EMUSEN_HW_EVENT_DMA           32u
#define EMUSEN_HW_EVENT_IRQ           64u
#define EMUSEN_HW_EVENT_NMI           128u
#define EMUSEN_HW_EVENT_APU           256u
#define EMUSEN_HW_EVENT_MAPPER        512u
#define EMUSEN_HW_EVENT_GPU_CMD       1024u
#define EMUSEN_HW_EVENT_COPROCESSOR   2048u

#define EMUSEN_HW_EVENTS_LAST_FRAME    0u
#define EMUSEN_HW_EVENTS_CURRENT_FRAME 1u

#define EMUSEN_HW_EVENT_FLAG_LATCH_SECOND 1u /* second write of a two-write PPU/VDP latch */
#define EMUSEN_HW_EVENT_FLAG_HDMA         2u /* scanline HDMA transfer rather than general DMA */
#define EMUSEN_HW_EVENT_FLAG_IGNORED      4u /* write ignored/blocked by active rendering hardware */

#define EMUSEN_RASTER_NONE (-1)
#define EMUSEN_RASTER_ANY  (-2)

#define EMUSEN_RASTER_VBLANK          1u
#define EMUSEN_RASTER_HBLANK          2u
#define EMUSEN_RASTER_ODD_FIELD       4u
#define EMUSEN_RASTER_DISPLAY_ENABLED 8u

/* @since 1.20, DEBUG_CDL: configuration flags, write modes, and per-byte classification bits. */
#define EMUSEN_CDL_CFG_ARM     1u /* record classifications into space's CDL bitmap during debug_run_frame */
#define EMUSEN_CDL_CFG_CLEAR   2u /* zero space's CDL bitmap */
#define EMUSEN_CDL_WRITE_SET   0u /* overwrite [address .. address+len) in space's CDL bitmap */
#define EMUSEN_CDL_WRITE_OR    1u /* bitwise-OR data into [address .. address+len) */

#define EMUSEN_CDL_EXEC_OPCODE  1u   /* 0x01: fetched as first byte of an executed instruction */
#define EMUSEN_CDL_EXEC_OPERAND 2u   /* 0x02: fetched as trailing/immediate byte of an executed instruction */
#define EMUSEN_CDL_DATA_READ    4u   /* 0x04: read as data by CPU or DMA */
#define EMUSEN_CDL_DATA_WRITE   8u   /* 0x08: written as data (RAM/WRAM/VRAM spaces) */
#define EMUSEN_CDL_JUMP_TARGET  16u  /* 0x10: target of a taken branch or jump */
#define EMUSEN_CDL_SUB_ENTRY    32u  /* 0x20: target of a CALL / JSR / JAL / interrupt vector */
#define EMUSEN_CDL_DRAWN_PPU    64u  /* 0x40: fetched by PPU/VDP/GPU for background, sprite or texture rendering */
#define EMUSEN_CDL_PCM_AUDIO    128u /* 0x80: fetched by APU/SPU/DPCM sample DMA */

/* ---- Open enumerations ----------------------------------------------------------------- */
enum emusen_pixel_format {          /* section 6.6 */
    EMUSEN_PIXEL_RGBA8888 = 0,      /* bytes R, G, B, A; every host accepts it */
    EMUSEN_PIXEL_BGRA8888 = 1,      /* bytes B, G, R, A */
    EMUSEN_PIXEL_RGB565   = 2       /* little-endian 16-bit words */
};

enum emusen_state_kind {            /* section 6.9 */
    EMUSEN_STATE_FULL     = 0,      /* the save state; written after the core's threads settle */
    EMUSEN_STATE_SNAPSHOT = 1       /* SNAPSHOT: for rewind and run-ahead */
};

enum emusen_event_kind {            /* section 6.19; a host skips kinds it does not know */
    EMUSEN_EVENT_AUDIO_RATE   = 1,  /* a: the new rate in Hz */
    EMUSEN_EVENT_GEOMETRY     = 2,  /* a: width, b: height of the picture now produced */
    EMUSEN_EVENT_STATE_SIZE   = 3,  /* a: the new size of state kind b */
    EMUSEN_EVENT_BATTERY      = 4,  /* a: the battery file that changed */
    EMUSEN_EVENT_LOG          = 5,  /* a: records waiting in emusen_core_log_drain */
    EMUSEN_EVENT_MACHINE_INFO = 6,  /* the machine descriptor changed, or events were lost; read everything again */
    /* @since 1.17 (section 6.42): a level a port's device outputs, a motor or a light that machine info's
     * ports[].outputs declares. a: (port << 32) | output; b: its level over the frame, 0 to 65535. Raised on a change,
     * and for every declared output after the first call that runs the machine once machine info has been read. */
    EMUSEN_EVENT_OUTPUT       = 7,
    /* @since 1.4 (section 6.25): a drive is about to read its disc at a place. a: (drive << 32) | file, the drive
     * machine info's and the file an emusen_file.which of the call that gave the drive its disc (EMUSEN_FILE_MEDIA + n)
     * or EMUSEN_FILE_IMAGE; b: the byte offset in that file. Raised at a seek's start for its target, and again before
     * the drive reads 1 MiB or more past the offset last named in that file, or in another file. A hint: a host may
     * read there ahead of the drive or skip it, and the machine runs the same either way. */
    EMUSEN_EVENT_MEDIA_SEEK   = 8
};

/* The canonical controls a core maps its pad bits onto; append-only, PadButton's order (section 6.3). */
enum emusen_control {
    EMUSEN_CONTROL_B = 0, EMUSEN_CONTROL_Y = 1, EMUSEN_CONTROL_SELECT = 2, EMUSEN_CONTROL_START = 3,
    EMUSEN_CONTROL_UP = 4, EMUSEN_CONTROL_DOWN = 5, EMUSEN_CONTROL_LEFT = 6, EMUSEN_CONTROL_RIGHT = 7,
    EMUSEN_CONTROL_A = 8, EMUSEN_CONTROL_X = 9, EMUSEN_CONTROL_L = 10, EMUSEN_CONTROL_R = 11,
    EMUSEN_CONTROL_L2 = 12, EMUSEN_CONTROL_R2 = 13, EMUSEN_CONTROL_L3 = 14, EMUSEN_CONTROL_R3 = 15
};

/* The canonical axes, PadAxis's order: sticks -1..1 with right and down positive, triggers 0..1 (section 6.8). */
enum emusen_axis {
    EMUSEN_AXIS_LEFT_X = 0, EMUSEN_AXIS_LEFT_Y = 1, EMUSEN_AXIS_RIGHT_X = 2, EMUSEN_AXIS_RIGHT_Y = 3,
    EMUSEN_AXIS_LEFT_TRIGGER = 4, EMUSEN_AXIS_RIGHT_TRIGGER = 5
};

/* ---- Structures ------------------------------------------------------------------------ */
typedef struct emusen_file {        /* a file the host read for this game (section 6.2); 32 bytes since 1.16, 24 at 1.0 */
    uint32_t size;                  /* unused: an array's element size is create_params.file_size */
    uint32_t which;                 /* 0 the battery save; others from machine info or firmware_for */
    const uint8_t *data;
    size_t len;
    const char *name;               /* @since 1.16: a named file's relative path (EMUSEN_FILE_NAMED and up), else null */
} emusen_file;

typedef struct emusen_create_params { /* 120 bytes; 88 at 1.0, the least a core accepts */
    uint32_t size;
    uint32_t host_abi_version;      /* EMUSEN_CORE_ABI_VERSION the host was built with */
    const uint8_t *image;           /* the game file's bytes; the core parses it */
    size_t image_len;
    const uint8_t *settings;        /* UTF-8 "key=value" lines, create-time and run-time keys together */
    size_t settings_len;
    const emusen_file *files;
    size_t file_count;
    size_t file_size;               /* sizeof(emusen_file) as the host knows it */
    uint64_t pixel_formats;         /* bit n: emusen_pixel_format n accepted; bit 0 is always accepted */
    uint8_t *error;                 /* optional: a refusal's UTF-8 detail, NUL-terminated within error_len */
    size_t error_len;
    uint32_t flags;                 /* @since 1.3: EMUSEN_CREATE_LENT; absent from a shorter struct, which reads as zero */
    const struct emusen_device_lend *device; /* @since 1.9, DEVICE_PICTURE: the host's device lent, or null; 104 bytes with it */
    const char *system;             /* @since 1.11: with a null image, the system to start empty (core info's starts_empty);
                                     * @since 1.15: beside an image too, the system the host routed the image to */
    const char *image_path;         /* @since 1.16, IMAGE_PATH: the file the image's bytes are, unaltered, UTF-8; else null */
} emusen_create_params;

/* @since 1.9, DEVICE_PICTURE (section 6.29): the host's Vulkan device, lent to a core that claims the bit. Handles are
 * Vulkan's, as integers. The device is Vulkan 1.2 or later with timeline semaphores enabled; the queue named is the
 * core's alone to submit to. The core makes what it draws on it and destroys only that, never the lender's objects.
 * `done` is the host's timeline semaphore: the host signals it, on the device and in order, with the value of every
 * picture emusen_core_frame_device answered once it no longer reads it (one signal may cover several), and the core
 * does not write such a picture's memory again before `done` has reached its value. A host that stops signalling stalls the core's device and then its machine; nothing is
 * corrupted. 64 bytes. */
typedef struct emusen_device_lend {
    uint32_t size;
    uint32_t api_version;           /* the device's VK_API_VERSION */
    void (*get_instance_proc_addr)(void); /* the loader's vkGetInstanceProcAddr */
    uint64_t instance;              /* VkInstance */
    uint64_t physical_device;       /* VkPhysicalDevice */
    uint64_t device;                /* VkDevice */
    uint32_t queue_family;          /* the lent queue's family, which has compute */
    uint32_t queue_index;           /* the lent queue's index in it */
    uint32_t host_queue_family;     /* the family of the host's own queue, which reads what the core hands */
    uint32_t reserved;
    uint64_t done;                  /* VkSemaphore, timeline, the host's */
} emusen_device_lend;

/* @since 1.9, DEVICE_PICTURE: the frame's picture on the lent device. A core fills everything but `size`. The buffer
 * is shared with the host's queue family; the picture is `height` rows of `stride` bytes from `offset`, in `format`;
 * it is written once the core's timeline semaphore `ready` reaches `value`, which counts the pictures handed. 56 bytes. */
typedef struct emusen_device_frame {
    uint32_t size;
    uint32_t format;                /* enum emusen_pixel_format, RGBA8888 */
    uint64_t buffer;                /* VkBuffer */
    uint64_t offset;
    int32_t width;
    int32_t height;
    int32_t stride;
    uint32_t reserved;
    uint64_t ready;                 /* VkSemaphore, timeline, the core's */
    uint64_t value;
} emusen_device_frame;

/* @since 1.18, DEVICE_RING (section 6.43): one image of a ring the host made on its device, its memory exported. The
 * handle is the host's (an OPAQUE_FD, or an OPAQUE_WIN32 handle on Windows); a core duplicates what it keeps before
 * importing it. The image is 2D, one layer and level, optimal tiling, in a dedicated allocation. 40 bytes. */
typedef struct emusen_ring_image {
    uint32_t size;
    uint32_t memory_type;           /* the memory type index on the card */
    uint64_t handle;
    uint64_t allocation_size;
    uint32_t width;
    uint32_t height;
    uint32_t format;                /* VkFormat, R8G8B8A8_UNORM */
    uint32_t usage;                 /* the VkImageUsageFlags it was made with */
} emusen_ring_image;

/* @since 1.18, DEVICE_RING: the ring. `ready` is a timeline semaphore the core signals with each picture's value once
 * the slot holds it; `done` one the host signals with that value once it no longer reads the slot, before which the
 * core does not write the slot again. Each slot's ownership crosses by a release to and an acquire from
 * VK_QUEUE_FAMILY_EXTERNAL on both devices every frame. Both handles are the host's, as the images'. 72 bytes. */
typedef struct emusen_ring_lend {
    uint32_t size;
    uint32_t count;                 /* images */
    const emusen_ring_image *images;
    size_t image_size;              /* sizeof(emusen_ring_image) as the host knows it */
    uint64_t ready;                 /* timeline semaphore, the core signals */
    uint64_t done;                  /* timeline semaphore, the host signals */
    uint8_t device_uuid[16];        /* VkPhysicalDeviceIDProperties of the host's card */
    uint8_t driver_uuid[16];
} emusen_ring_lend;

/* @since 1.18, DEVICE_RING: the frame's picture in the ring. A core fills everything but `size`. 40 bytes. */
typedef struct emusen_ring_frame {
    uint32_t size;
    uint32_t slot;                  /* the image holding the picture */
    int32_t width;                  /* the picture, from the image's top left */
    int32_t height;
    uint64_t value;                 /* `ready` reaches it once the slot holds the picture; counts from 1 on each ring */
    uint32_t fields;                /* 0 a progressive frame, 1 one field, 2 two fields woven */
    uint32_t field;                 /* with one field: 0 the top, 1 the bottom */
    uint32_t aspect_num;            /* display aspect; 0/0 for square pixels */
    uint32_t aspect_den;
} emusen_ring_frame;

typedef struct emusen_frame_info {  /* 64 bytes since 1.13; 56 at 1.0, the least a core accepts */
    uint32_t size;
    uint32_t format;                /* enum emusen_pixel_format, one the host accepted */
    int32_t width;
    int32_t height;
    int32_t stride;                 /* bytes per row in frame_copy's output */
    int32_t row_repeat;             /* each row is shown this many times; 1 without ROW_REPEAT */
    uint32_t flags;                 /* EMUSEN_FRAME_WALKED, since 1.13 EMUSEN_FRAME_CHEATS_HELD */
    uint32_t aspect_num;            /* display aspect of this picture; 0/0 for square pixels */
    uint32_t aspect_den;
    uint32_t reserved;
    int64_t serial;                 /* moves only when the picture does with FRAME_SERIAL; the frame count without */
    int64_t bytes;                  /* frame_copy's whole length */
    int32_t lines;                  /* @since 1.13 (section 6.35): the console's lines in this picture where it is drawn
                                     * at a whole multiple of them, dividing height; 0, its rows are its lines */
    uint32_t reserved2;
} emusen_frame_info;

/* @since 1.10, RAW_PICTURE (section 6.30): the picture of the frame frame_copy holds, before the core's palette, in the
 * encoding machine info's video.raw[n] names. It covers the frame's rectangle at its own sampling; `height` rows of
 * `stride` bytes, each value `element` bytes, little-endian. A core fills everything but `size`. 32 bytes. */
typedef struct emusen_raw_frame {
    uint32_t size;
    uint32_t element;               /* bytes per value, as video.raw[n].element */
    int32_t width;                  /* values per row */
    int32_t height;                 /* rows */
    int32_t stride;                 /* bytes per row in raw_copy's output */
    uint32_t reserved;
    int64_t bytes;                  /* raw_copy's whole length */
} emusen_raw_frame;

typedef struct emusen_event {       /* 24 bytes */
    uint32_t size;
    uint32_t kind;                  /* enum emusen_event_kind */
    int64_t a;
    int64_t b;
} emusen_event;

typedef struct emusen_media {       /* @since 1.1, MEDIA: a disc for a drive (section 6.23); 56 bytes since 1.16, 48 at 1.1 */
    uint32_t size;
    uint32_t flags;                 /* EMUSEN_MEDIA_RESTORE, and since 1.3 EMUSEN_MEDIA_LENT */
    const uint8_t *image;           /* the disc's image or sheet, as create's; null empties the drive */
    size_t image_len;
    const emusen_file *files;       /* its companions, from EMUSEN_FILE_MEDIA */
    size_t file_count;
    size_t file_size;               /* sizeof(emusen_file) as the host knows it */
    const char *image_path;         /* @since 1.16, IMAGE_PATH: the disc's file, as create's image_path */
} emusen_media;

/* @since 1.20, DEBUG_TRACE: one executed instruction record; 136 bytes, align 8, zero implicit padding. */
typedef struct emusen_trace_record {
    uint32_t size;                  /* sizeof(emusen_trace_record) == 136; array stride is trace's record_size */
    uint32_t flags;                 /* EMUSEN_TRACE_REC_* */
    uint64_t cycle;                 /* monotonic processor or master cycle at instruction fetch */
    uint64_t pc;                    /* instruction address (PBR:PC on 65816, virtual PC on MIPS/SH-2) */
    uint64_t mem_addr;              /* effective memory address when MEM_READ or MEM_WRITE is set, else 0 */
    uint64_t mem_value;             /* value loaded or stored when MEM_READ or MEM_WRITE is set, else 0 */
    int32_t scanline;               /* raster scanline at fetch, or -1 if none */
    int32_t dot;                    /* raster dot/H-clock at fetch, or -1 if none */
    uint32_t disasm_flags;          /* EMUSEN_DISASM_* mode active when this instruction executed */
    uint8_t processor;              /* processor id in machine info's processors[] */
    uint8_t insn_len;               /* valid bytes in insn_bytes, 0..8 */
    uint8_t reg_count;              /* valid entries in reg_indices and regs, 0..8 */
    uint8_t mem_space;              /* space id in machine info's spaces[], or 0xFF when unmapped/bus */
    uint8_t insn_bytes[8];          /* raw instruction bytes fetched */
    uint8_t reg_indices[8];         /* indices into processors[processor].registers[] */
    uint64_t regs[8];               /* register values before execution, corresponding to reg_indices[0..reg_count] */
} emusen_trace_record;

/* @since 1.20, DEBUG_EVENTS: one hardware/raster event on a frame; 32 bytes, align 4, zero implicit padding. */
typedef struct emusen_hw_event {
    uint32_t size;                  /* sizeof(emusen_hw_event) == 32; array stride is debug_events's event_size */
    uint32_t category;              /* single EMUSEN_HW_EVENT_* bit */
    int32_t scanline;               /* 0..total_scanlines-1, or -1 if non-raster */
    int32_t dot;                    /* 0..dots_per_scanline-1, or -1 if non-raster */
    uint32_t address;               /* MMIO register, VRAM/CGRAM/OAM offset, or bus address */
    uint32_t value;                 /* value read/written, IRQ vector, or packet/transfer word */
    uint32_t pc;                    /* originating processor PC (low 32 bits) or DMA source address */
    uint8_t processor;              /* originating processor id, or 0xFF for autonomous hardware */
    uint8_t channel;                /* DMA/HDMA/audio channel index, or 0xFF when unused */
    uint8_t width;                  /* access width in bytes (1, 2, 4, 8), or 0 for signal/interrupt */
    uint8_t flags;                  /* EMUSEN_HW_EVENT_FLAG_* */
} emusen_hw_event;

/* @since 1.20, DEBUG_EVENTS: the video hardware's current beam position and frame geometry; 32 bytes, align 8. */
typedef struct emusen_raster_pos {
    uint32_t size;                  /* sizeof(emusen_raster_pos) == 32 */
    uint32_t flags;                 /* EMUSEN_RASTER_* */
    uint64_t frame;                 /* current frame number */
    int32_t scanline;               /* current scanline, or -1 if non-raster */
    int32_t dot;                    /* current dot/H-clock, or -1 if non-raster */
    uint32_t total_scanlines;       /* scanlines per frame (e.g. 262 NTSC, 312 PAL, 154 GB), or 0 */
    uint32_t dots_per_scanline;     /* nominal dots per scanline (e.g. 341 NES, 340 SNES, 456 GB), or 0 */
} emusen_raster_pos;

/* ---- Library-level calls: no machine, any thread, before and after any machine ----------------- */
uint32_t emusen_core_abi_version(void);                         /* (major << 16) | minor */
uint64_t emusen_core_capabilities(void);                        /* EMUSEN_CAP_* claimed */
int64_t  emusen_core_info(uint8_t *out, size_t len);            /* core info, JSON (section 6.3) */
int64_t  emusen_core_settings_schema(uint8_t *out, size_t len); /* the settings schema, a JSON array (section 6.13) */
/* What an image needs, from its bytes alone and without a machine: a JSON array of firmware entries. @since 1.12 an
 * entry may list md5, the lower-case MD5s of the images the core accepts whatever their name (section 6.32). @since 1.19
 * an entry may name its need, an id of the core's: entries sharing one are alternatives, any one of which will do, in
 * core info's firmware lists as here (section 6.44). */
int64_t  emusen_core_firmware_for(const uint8_t *image, size_t image_len, uint8_t *out, size_t len);
/* Words for a status, UTF-8; EMUSEN_NOT_SUPPORTED for a code the core never returns. */
int64_t  emusen_core_status_text(int32_t status, uint8_t *out, size_t len);
/* Where a panic is written before the process aborts; the first path given stands. */
int32_t  emusen_core_set_crash_log(const char *path);
/* @since 1.17, EXPECT (section 6.42): the SHA-256 of the bytes the host approved for what this library serves, 64
 * lower-case hexadecimal digits. Called once, right after loading and before any other export. The library compares
 * the bytes it will run with it before running any of them: 0 on a match, EMUSEN_NOT_EXPECTED otherwise, after which
 * it runs nothing it serves, create refuses with EMUSEN_NOT_EXPECTED, and info and status_text name both hashes. */
int32_t  emusen_core_expect(const char *sha256);
/* Log records as lines "level<TAB>category<TAB>text<LF>", whole records only, drained as copied; returns the
 * bytes copied, or with a null `out` the bytes waiting. A null machine drains the library's own records. */
int64_t  emusen_core_log_drain(emusen_machine *machine, uint8_t *out, size_t len);

/* ---- Lifecycle ------------------------------------------------------------------------- */
/* The machine for params' image; null on refusal with the reason in `status` and the detail in params' error.
 * Since 1.11 a null image with `system` naming a system whose core info says starts_empty makes that console with
 * nothing in it (section 6.31); another system, or none, is refused with EMUSEN_BAD_IMAGE. Since 1.15 `system`
 * beside an image names the system the host routed it to, which a core that cannot tell its systems apart makes; a
 * system core info does not list is refused with EMUSEN_BAD_IMAGE, and null leaves the core's own rule (section
 * 6.40). A failed create leaves nothing to free. Nothing in params is kept past the call, but for what
 * EMUSEN_CREATE_LENT lends. */
emusen_machine *emusen_core_create(const emusen_create_params *params, int32_t *status);
/* From any thread, provided no other call on that machine is in flight; every thread of the machine has stopped
 * when it returns. */
int32_t emusen_core_free(emusen_machine *machine);
int32_t emusen_core_reset(emusen_machine *machine);                                        /* RESET */
int64_t emusen_core_machine_info(const emusen_machine *machine, uint8_t *out, size_t len); /* JSON (section 6.4); @since 1.5
                                    its state.picture_settles, the frames after a load whose pictures may differ (6.9) */
/* The detail of the last failing call on this machine, in words; never parsed. */
int64_t emusen_core_last_error(const emusen_machine *machine, uint8_t *out, size_t len);

/* ---- A frame --------------------------------------------------------------------------- */
int32_t emusen_core_advance(emusen_machine *machine, uint64_t *detail);
int32_t emusen_core_present(emusen_machine *machine);                          /* PRESENT */
int32_t emusen_core_set_options(emusen_machine *machine, uint32_t flags);      /* EMUSEN_OPTION_* */
int64_t emusen_core_frame_count(const emusen_machine *machine);
/* Nanoseconds per phase, in machine info's phases order; returns the count. */
int64_t emusen_core_phases(const emusen_machine *machine, int64_t *out, size_t len);  /* PHASES */
/* Queued events copied and removed, at most `count`; returns the number copied, or with a null `out` the number
 * waiting. Drained after advance, state_load and set_settings. */
int64_t emusen_core_events(emusen_machine *machine, emusen_event *out, size_t count, size_t event_size);

/* ---- Picture --------------------------------------------------------------------------- */
int32_t emusen_core_frame_info(const emusen_machine *machine, emusen_frame_info *out);
int64_t emusen_core_frame_copy(const emusen_machine *machine, uint8_t *out, size_t len);
/* @since 1.9, DEVICE_PICTURE: after advance (and present), 1 with the frame's picture on the lent device as `out` says,
 * 0 when this frame's picture is not there and frame_copy has it, or a status. frame_copy still answers on a frame
 * whose picture is on the device, waiting for it. */
int32_t emusen_core_frame_device(emusen_machine *machine, emusen_device_frame *out);
/* @since 1.18, DEVICE_RING: the ring lent, replacing the last once every picture handed on it is released; a null ring
 * withdraws it. NOT_SUPPORTED for a ring on another card than the core's, or that the core cannot import. */
int32_t emusen_core_ring_lend(emusen_machine *machine, const emusen_ring_lend *ring);
/* @since 1.18, DEVICE_RING: after advance, 1 with the frame's picture in the ring as `out` says, 0 when it is not there
 * (frame_copy has it, or there is none), or a status. A picture larger than the ring is held, MACHINE_INFO raised with
 * its maxima, and handed at the first call after a ring that holds it is lent. */
int32_t emusen_core_frame_ring(emusen_machine *machine, emusen_ring_frame *out);
/* @since 1.10, RAW_PICTURE: bit n keeps machine info's video.raw[n] for every frame drawn from the next advance on; zero,
 * the state at create, keeps none. A bit past the list is refused with EMUSEN_NOT_SUPPORTED and nothing changes. The
 * selection is the host's: no part of a state, kept across reset and state_load. */
int32_t emusen_core_raw_select(emusen_machine *machine, uint64_t mask);
/* @since 1.10, RAW_PICTURE: 1 with the shape of the raw picture in encoding `raw` of the frame frame_copy holds, 0 when that
 * frame has none (every field but `size` then zero), EMUSEN_NOT_SUPPORTED for a `raw` past machine info's list. */
int32_t emusen_core_raw_info(const emusen_machine *machine, uint32_t raw, emusen_raw_frame *out);
/* @since 1.10, RAW_PICTURE: its values, copied out; 0 bytes when the frame has none. */
int64_t emusen_core_raw_copy(const emusen_machine *machine, uint32_t raw, uint8_t *out, size_t len);

/* ---- Sound: interleaved stereo int16 --------------------------------------------------- */
int32_t emusen_core_audio_rate(const emusen_machine *machine);           /* the rate of the next sample drained */
int64_t emusen_core_audio_buffered(const emusen_machine *machine);       /* samples, two per stereo frame */
/* Whole stereo frames, at most max_frames, never across a rate change; the samples written, and their rate in
 * `rate`. A null `out` asks how many are buffered. */
int64_t emusen_core_audio_drain(emusen_machine *machine, int16_t *out, size_t len, int64_t max_frames, int32_t *rate);
int32_t emusen_core_set_audio_limit(emusen_machine *machine, uint64_t samples);  /* drop-oldest bound */
int64_t emusen_core_audio_peek(const emusen_machine *machine, int16_t *out, size_t len); /* AUDIO_PEEK */
int32_t emusen_core_set_mutes(emusen_machine *machine, uint32_t mask);          /* MUTES; bit n, channel n */

/* ---- Input ----------------------------------------------------------------------------- */
/* Bits set in `changed` take mask's values; the bits are machine info's controller's. */
int32_t emusen_core_set_buttons(emusen_machine *machine, uint32_t port, uint32_t mask, uint32_t changed);
int32_t emusen_core_set_axis(emusen_machine *machine, uint32_t port, uint32_t axis, double value); /* AXES */

/* ---- State ----------------------------------------------------------------------------- */
int64_t emusen_core_state_size(const emusen_machine *machine, uint32_t kind);
int64_t emusen_core_state_save(emusen_machine *machine, uint32_t kind, uint8_t *out, size_t len);
/* Any kind's bytes; a failed load changes nothing. */
int32_t emusen_core_state_load(emusen_machine *machine, const uint8_t *data, size_t len);
/* One line per field: offset, length, type, path. */
int64_t emusen_core_state_layout(const emusen_machine *machine, uint32_t kind, uint8_t *out, size_t len);

/* ---- Memory spaces, by the ids machine info lists -------------------------------------- */
/* @since 1.14 (section 6.39) a space in machine info's spaces[] may carry byte_order, "big" or "little": the order the
 * core stores a word of it in. Absent, the system's order, as the systems table gives it. Reads are byte by byte. */
int64_t emusen_core_space_size(const emusen_machine *machine, uint32_t space);
int64_t emusen_core_space_read(emusen_machine *machine, uint32_t space, uint32_t address, uint8_t *out, size_t len);
int64_t emusen_core_space_write(emusen_machine *machine, uint32_t space, uint32_t address, const uint8_t *data, size_t len);

/* ---- Battery --------------------------------------------------------------------------- */
int64_t emusen_core_battery(const emusen_machine *machine, uint32_t which, uint8_t *out, size_t len, uint32_t *flags);
int32_t emusen_core_battery_saved(emusen_machine *machine, uint32_t which);

/* ---- Cheats: resolved by the host's codecs; each returns the entries taken ---------------- */
/* (address, value, compare) triples, EMUSEN_NO_COMPARE for none; zero clears them. */
int64_t emusen_core_set_rom_patches(emusen_machine *machine, const uint32_t *triples, size_t count); /* ROM_PATCHES */
/* (space, address, value, compare) quads the core applies at its frame's end; zero clears them. */
int64_t emusen_core_set_cheat_pokes(emusen_machine *machine, const uint32_t *quads, size_t count);   /* CHEAT_POKES */

/* ---- Settings, keys from the schema ---------------------------------------------------- */
/* "key=value" lines applied together; run-scope keys only. */
int32_t emusen_core_set_settings(emusen_machine *machine, const uint8_t *text, size_t len);          /* SETTINGS */
/* A JSON object of key to sentence, for the machine's current values. */
int64_t emusen_core_setting_notes(const emusen_machine *machine, uint8_t *out, size_t len);          /* SETTING_NOTES */

/* ---- Debug (section 6.14) -------------------------------------------------------------- */
/* DEBUG: the flags, the depth step over/out stop at (INT32_MIN unarmed) and the guard (-1 unarmed). */
int32_t emusen_core_debug_set(emusen_machine *machine, uint32_t flags, int32_t depth_target, int32_t depth_guard);
/* DEBUG_STACK: the registry's call stack as (source, target) pairs, innermost last. */
int32_t emusen_core_debug_set_stack(emusen_machine *machine, const uint32_t *pairs, size_t count);
/* DEBUG: processor's enabled breakpoints as pairs of first and last address. */
int32_t emusen_core_debug_set_breakpoints(emusen_machine *machine, uint32_t processor, const int32_t *pairs, size_t count);
/* DEBUG: ranges as (space, first, last) triples of an EMUSEN_RANGE_* kind; 2 and 3 only with DEBUG_READS. */
int32_t emusen_core_debug_set_ranges(emusen_machine *machine, uint32_t kind, const uint32_t *triples, size_t count);
/* DEBUG: the frame through the observed loop; its EMUSEN_STOP_* bits, zero at the frame's end, with the processor
 * that stopped and its program counter. */
int32_t emusen_core_debug_run_frame(emusen_machine *machine, uint32_t flags, uint32_t *processor, uint64_t *pc, uint64_t *detail);
/* DEBUG: the logs, copied and forgotten only when they all fit; each returns the entry count. */
int64_t emusen_core_debug_writes(emusen_machine *machine, uint32_t *out, size_t len);   /* (space, address, value, pc) */
int64_t emusen_core_debug_calls(emusen_machine *machine, uint32_t *out, size_t len);    /* (kind, source, target) */
int64_t emusen_core_debug_profile(emusen_machine *machine, int64_t *out, size_t len);   /* (owner, instructions) */
int64_t emusen_core_debug_coverage(emusen_machine *machine, uint32_t processor, uint8_t *out, size_t len, int64_t *recorded);
int64_t emusen_core_debug_counters(emusen_machine *machine, int64_t *out, size_t len);  /* depth, unmatched returns */
int32_t emusen_core_debug_pc(const emusen_machine *machine, uint32_t processor, uint64_t *pc);
/* DEBUG_REGISTERS: the values, in machine info's processors[].registers order; returns the count. @since 1.13 the id may
 * also be a unit's (machine info's units[], ids 256 and above, section 6.33), the values in its registers order. */
int64_t emusen_core_debug_registers(const emusen_machine *machine, uint32_t processor, int64_t *out, size_t len);
/* DEBUG_DISASSEMBLE: `count` instructions from `address` as a JSON array of records. */
int64_t emusen_core_debug_disassemble(emusen_machine *machine, uint32_t processor, uint32_t space, uint32_t address,
                                      uint32_t count, uint8_t *out, size_t len);
/* @since 1.2, DEBUG_READS: the read log as (space, address, value, pc, kind), kind the range kind that logged it:
 * READ_WATCH a byte read and its value, READ_BREAK a byte about to be read and the value space_read gives there. */
int64_t emusen_core_debug_reads(emusen_machine *machine, uint32_t *out, size_t len);

/* @since 1.13, DEBUG_TRANSLATE (section 6.38): the address processor's bus sees for `address`, by its own translation
 * (a TLB consulted, never faulted, nothing changed): 1 with *bus written, 0 where nothing maps it, or a status. */
int32_t emusen_core_debug_translate(const emusen_machine *machine, uint32_t processor, uint32_t address, uint32_t *bus);

/* @since 1.20, DEBUG_SET_REGISTER: writes register index of processor or unit (>= 256), masked to its declared bit width. */
int32_t emusen_core_debug_set_register(emusen_machine *machine, uint32_t processor, uint32_t index, uint64_t value);
/* @since 1.20, DEBUG_DISASSEMBLE_EX: as debug_disassemble with EMUSEN_DISASM_* mode overrides; unknown bits return NOT_SUPPORTED. */
int64_t emusen_core_debug_disassemble_ex(emusen_machine *machine, uint32_t processor, uint32_t space, uint32_t address,
                                         uint32_t count, uint32_t flags, uint8_t *out, size_t len);
/* @since 1.20, DEBUG_TRACE: arms instruction tracing by processor_mask (0 disarms); kept across reset and state_load. */
int32_t emusen_core_debug_set_trace(emusen_machine *machine, uint32_t processor_mask, uint32_t flags);
/* @since 1.20, DEBUG_TRACE: drains at most count records at stride record_size (>= 136), or returns waiting count if out is null. */
int64_t emusen_core_debug_trace(emusen_machine *machine, emusen_trace_record *out, size_t count, size_t record_size);
/* @since 1.20, DEBUG_EVENTS: arms hardware event logging and raster halt targets (EMUSEN_RASTER_NONE/ANY); kept across reset/load. */
int32_t emusen_core_debug_set_events(emusen_machine *machine, uint32_t categories, int32_t stop_scanline,
                                     int32_t stop_dot);
/* @since 1.20, DEBUG_EVENTS: copies min(count, total) events from which at stride event_size (>= 32), returning total count. */
int64_t emusen_core_debug_events(const emusen_machine *machine, uint32_t which, emusen_hw_event *out, size_t count,
                                 size_t event_size);
/* @since 1.20, DEBUG_EVENTS: writes the current raster position and frame raster dimensions into out. */
int32_t emusen_core_debug_raster(const emusen_machine *machine, emusen_raster_pos *out);
/* @since 1.20, DEBUG_CDL: configures 8-bit Code/Data Logger tracking on space (EMUSEN_CDL_CFG_*; 0 disarms without clearing). */
int32_t emusen_core_debug_set_cdl(emusen_machine *machine, uint32_t space, uint32_t flags);
/* @since 1.20, DEBUG_CDL: copies min(len, cdl_size - address) CDL bytes from space, or returns total size when out is null. */
int64_t emusen_core_debug_cdl_read(const emusen_machine *machine, uint32_t space, uint32_t address, uint8_t *out,
                                   size_t len);
/* @since 1.20, DEBUG_CDL: overwrites (SET) or bitwise-ORs (OR) len CDL bytes at address in space; returns bytes applied. */
int32_t emusen_core_debug_cdl_write(emusen_machine *machine, uint32_t space, uint32_t address, const uint8_t *data,
                                    size_t len, uint32_t mode);

/* ---- Telemetry and presence (sections 6.34, 6.36), @since 1.13 ------------------------ */
/* TELEMETRY: the values of machine info's "telemetry" entries, in their order, as of the last call that ran the
 * machine; copies min(len, count) and returns the count. Never allocates and never changes the machine. */
int64_t emusen_core_telemetry(const emusen_machine *machine, int64_t *out, size_t len);
/* PRESENCE: a controller in `port` (present 1) or none (0), as the console's own hardware shows it to the game; part of
 * the state where that hardware keeps it. A port past machine info's is EMUSEN_NO_SUCH_PORT; another value of present is
 * EMUSEN_NOT_SUPPORTED. */
int32_t emusen_core_set_present(emusen_machine *machine, uint32_t port, uint32_t present);

/* ---- Media (section 6.23), @since 1.1 ------------------------------------------------- */
/* @since 1.6 (section 6.26): MEDIA is the library's, so a machine may list no drive in machine info; on one that
 * lists none, both calls answer EMUSEN_NO_SUCH_DRIVE for every drive and change nothing, which is not a fault. */
/* MEDIA: opens (1) or closes (0) the drive's lid or tray, as the player would; the core models what follows. */
int32_t emusen_core_media_lid(emusen_machine *machine, uint32_t drive, uint32_t open);
/* MEDIA: the disc in the drive replaced, refused with EMUSEN_LID_CLOSED unless the lid is open or RESTORE is set.
 * The core copies what it keeps, as at create, or borrows what EMUSEN_MEDIA_LENT lends; a refused disc leaves the
 * drive as it was. When it returns success the core holds no pointer into the disc the drive held before. */
int32_t emusen_core_media_insert(emusen_machine *machine, uint32_t drive, const emusen_media *media);

/* ---- Function types, one per export, so a host or a check can name each signature ------ */
typedef uint32_t (*emusen_core_abi_version_fn)(void);
typedef uint64_t (*emusen_core_capabilities_fn)(void);
typedef int64_t (*emusen_core_info_fn)(uint8_t *, size_t);
typedef int64_t (*emusen_core_settings_schema_fn)(uint8_t *, size_t);
typedef int64_t (*emusen_core_firmware_for_fn)(const uint8_t *, size_t, uint8_t *, size_t);
typedef int64_t (*emusen_core_status_text_fn)(int32_t, uint8_t *, size_t);
typedef int32_t (*emusen_core_set_crash_log_fn)(const char *);
typedef int64_t (*emusen_core_log_drain_fn)(emusen_machine *, uint8_t *, size_t);
typedef emusen_machine *(*emusen_core_create_fn)(const emusen_create_params *, int32_t *);
typedef int32_t (*emusen_core_free_fn)(emusen_machine *);
typedef int32_t (*emusen_core_reset_fn)(emusen_machine *);
typedef int64_t (*emusen_core_machine_info_fn)(const emusen_machine *, uint8_t *, size_t);
typedef int64_t (*emusen_core_last_error_fn)(const emusen_machine *, uint8_t *, size_t);
typedef int32_t (*emusen_core_advance_fn)(emusen_machine *, uint64_t *);
typedef int32_t (*emusen_core_present_fn)(emusen_machine *);
typedef int32_t (*emusen_core_set_options_fn)(emusen_machine *, uint32_t);
typedef int64_t (*emusen_core_frame_count_fn)(const emusen_machine *);
typedef int64_t (*emusen_core_phases_fn)(const emusen_machine *, int64_t *, size_t);
typedef int64_t (*emusen_core_events_fn)(emusen_machine *, emusen_event *, size_t, size_t);
typedef int32_t (*emusen_core_frame_info_fn)(const emusen_machine *, emusen_frame_info *);
typedef int64_t (*emusen_core_frame_copy_fn)(const emusen_machine *, uint8_t *, size_t);
typedef int32_t (*emusen_core_audio_rate_fn)(const emusen_machine *);
typedef int64_t (*emusen_core_audio_buffered_fn)(const emusen_machine *);
typedef int64_t (*emusen_core_audio_drain_fn)(emusen_machine *, int16_t *, size_t, int64_t, int32_t *);
typedef int32_t (*emusen_core_set_audio_limit_fn)(emusen_machine *, uint64_t);
typedef int64_t (*emusen_core_audio_peek_fn)(const emusen_machine *, int16_t *, size_t);
typedef int32_t (*emusen_core_set_mutes_fn)(emusen_machine *, uint32_t);
typedef int32_t (*emusen_core_set_buttons_fn)(emusen_machine *, uint32_t, uint32_t, uint32_t);
typedef int32_t (*emusen_core_set_axis_fn)(emusen_machine *, uint32_t, uint32_t, double);
typedef int64_t (*emusen_core_state_size_fn)(const emusen_machine *, uint32_t);
typedef int64_t (*emusen_core_state_save_fn)(emusen_machine *, uint32_t, uint8_t *, size_t);
typedef int32_t (*emusen_core_state_load_fn)(emusen_machine *, const uint8_t *, size_t);
typedef int64_t (*emusen_core_state_layout_fn)(const emusen_machine *, uint32_t, uint8_t *, size_t);
typedef int64_t (*emusen_core_space_size_fn)(const emusen_machine *, uint32_t);
typedef int64_t (*emusen_core_space_read_fn)(emusen_machine *, uint32_t, uint32_t, uint8_t *, size_t);
typedef int64_t (*emusen_core_space_write_fn)(emusen_machine *, uint32_t, uint32_t, const uint8_t *, size_t);
typedef int64_t (*emusen_core_battery_fn)(const emusen_machine *, uint32_t, uint8_t *, size_t, uint32_t *);
typedef int32_t (*emusen_core_battery_saved_fn)(emusen_machine *, uint32_t);
typedef int64_t (*emusen_core_set_rom_patches_fn)(emusen_machine *, const uint32_t *, size_t);
typedef int64_t (*emusen_core_set_cheat_pokes_fn)(emusen_machine *, const uint32_t *, size_t);
typedef int32_t (*emusen_core_set_settings_fn)(emusen_machine *, const uint8_t *, size_t);
typedef int64_t (*emusen_core_setting_notes_fn)(const emusen_machine *, uint8_t *, size_t);
typedef int32_t (*emusen_core_debug_set_fn)(emusen_machine *, uint32_t, int32_t, int32_t);
typedef int32_t (*emusen_core_debug_set_stack_fn)(emusen_machine *, const uint32_t *, size_t);
typedef int32_t (*emusen_core_debug_set_breakpoints_fn)(emusen_machine *, uint32_t, const int32_t *, size_t);
typedef int32_t (*emusen_core_debug_set_ranges_fn)(emusen_machine *, uint32_t, const uint32_t *, size_t);
typedef int32_t (*emusen_core_debug_run_frame_fn)(emusen_machine *, uint32_t, uint32_t *, uint64_t *, uint64_t *);
typedef int64_t (*emusen_core_debug_writes_fn)(emusen_machine *, uint32_t *, size_t);
typedef int64_t (*emusen_core_debug_calls_fn)(emusen_machine *, uint32_t *, size_t);
typedef int64_t (*emusen_core_debug_profile_fn)(emusen_machine *, int64_t *, size_t);
typedef int64_t (*emusen_core_debug_coverage_fn)(emusen_machine *, uint32_t, uint8_t *, size_t, int64_t *);
typedef int64_t (*emusen_core_debug_counters_fn)(emusen_machine *, int64_t *, size_t);
typedef int32_t (*emusen_core_debug_pc_fn)(const emusen_machine *, uint32_t, uint64_t *);
typedef int64_t (*emusen_core_debug_registers_fn)(const emusen_machine *, uint32_t, int64_t *, size_t);
typedef int64_t (*emusen_core_debug_disassemble_fn)(emusen_machine *, uint32_t, uint32_t, uint32_t, uint32_t, uint8_t *, size_t);
typedef int32_t (*emusen_core_media_lid_fn)(emusen_machine *, uint32_t, uint32_t);
typedef int32_t (*emusen_core_media_insert_fn)(emusen_machine *, uint32_t, const emusen_media *);
typedef int64_t (*emusen_core_debug_reads_fn)(emusen_machine *, uint32_t *, size_t);
typedef int32_t (*emusen_core_frame_device_fn)(emusen_machine *, emusen_device_frame *);
typedef int32_t (*emusen_core_raw_select_fn)(emusen_machine *, uint64_t);
typedef int32_t (*emusen_core_raw_info_fn)(const emusen_machine *, uint32_t, emusen_raw_frame *);
typedef int64_t (*emusen_core_raw_copy_fn)(const emusen_machine *, uint32_t, uint8_t *, size_t);
typedef int64_t (*emusen_core_telemetry_fn)(const emusen_machine *, int64_t *, size_t);
typedef int32_t (*emusen_core_set_present_fn)(emusen_machine *, uint32_t, uint32_t);
typedef int32_t (*emusen_core_debug_translate_fn)(const emusen_machine *, uint32_t, uint32_t, uint32_t *);
typedef int32_t (*emusen_core_expect_fn)(const char *);
typedef int32_t (*emusen_core_ring_lend_fn)(emusen_machine *, const emusen_ring_lend *);
typedef int32_t (*emusen_core_frame_ring_fn)(emusen_machine *, emusen_ring_frame *);
typedef int32_t (*emusen_core_debug_set_register_fn)(emusen_machine *, uint32_t, uint32_t, uint64_t);
typedef int64_t (*emusen_core_debug_disassemble_ex_fn)(emusen_machine *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint8_t *, size_t);
typedef int32_t (*emusen_core_debug_set_trace_fn)(emusen_machine *, uint32_t, uint32_t);
typedef int64_t (*emusen_core_debug_trace_fn)(emusen_machine *, emusen_trace_record *, size_t, size_t);
typedef int32_t (*emusen_core_debug_set_events_fn)(emusen_machine *, uint32_t, int32_t, int32_t);
typedef int64_t (*emusen_core_debug_events_fn)(const emusen_machine *, uint32_t, emusen_hw_event *, size_t, size_t);
typedef int32_t (*emusen_core_debug_raster_fn)(const emusen_machine *, emusen_raster_pos *);
typedef int32_t (*emusen_core_debug_set_cdl_fn)(emusen_machine *, uint32_t, uint32_t);
typedef int64_t (*emusen_core_debug_cdl_read_fn)(const emusen_machine *, uint32_t, uint32_t, uint8_t *, size_t);
typedef int32_t (*emusen_core_debug_cdl_write_fn)(emusen_machine *, uint32_t, uint32_t, const uint8_t *, size_t, uint32_t);

#ifdef __cplusplus
}
#endif
#endif
