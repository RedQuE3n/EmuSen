/*
 * emusen_platform.h - the C interface of EmuSen's platform library.
 *
 * The library holds EmuSen's platform components in Rust: Galaxia's paths and files, Endymion's input and sound,
 * Serenity's shaders and device, the file services, the shell, and the frontend API (emusen_crystal.h), which a front
 * end calls for what both offer. This header is the components' own interface; since 38 the systems table, the cheat
 * codecs, a firmware install, the card manager and a cheat database's install are the frontend API's alone
 * (EmuSen_RustPlatform.md, section 47.24); since 39 scraping is the emusen.scrape service's table alone (47.25); since
 * 40 Endymion reads and writes the four binding files and Galaxia names its files (EmuSen_Input.md, section 5.2); since
 * 45 Galaxia serves the front end's own settings rows (EmuSen_Galaxia.md, section 3.15); since 48 a cheat database the host
 * downloaded is installed here too, and a .cht read answers a game's own list (EmuSen_RustPlatform.md, section 56); since
 * 49 the emusen.scrape service 2.1 makes one of a game's own pictures its cover (EmuSen_Backend.md, section 30.6); since
 * 50 Galaxia reads the machine's battery (EmuSen_RustPlatform.md, section 58); since 51 Galaxia snapshots host hardware
 * and process resource telemetry; since 52 Endymion's gamepad bindings cover all 24 PadControls (buttons, triggers, and
 * stick directions); since 53 Galaxia exposes lock-free stack diagnostics, flight-recorder events, and watchdog dumps. The rules are argued in EmuSen_RustPlatform.md, section 3, and are the core ABI's (emusen_core.h) one layer up:
 *
 *  - The host calls and the library returns. The library never calls the host: what the C# reports through a
 *    delegate is returned to it, as a status, as words or as queued diagnostics.
 *  - Text is UTF-8, passed as a pointer and a length in bytes and never assumed to end in a NUL. A null pointer is
 *    a null string and is told apart from an empty one.
 *  - A result is copied into the caller's buffer by the length-query idiom: the call returns the whole length in
 *    bytes and writes only when the buffer holds all of it; a null buffer asks the length. Nothing passed in is
 *    kept after the call, except SDL's handle and a simulated pad or set plugged into another, which are said so
 *    where they are passed; the only pointers returned are handles the library made, with one exception, named
 *    where it is declared: the pixels of a readback Serenity's chain lends to a picture.
 *  - A return below zero is a status. EMUSEN_PLATFORM_ABSENT is an answer, not a failure: the thing asked for does
 *    not exist. The words for a failure are read with emusen_platform_last_error on the same thread.
 *  - Every call of Galaxia's is safe from any thread, concurrently with any other. A resampler, a router and an
 *    interface player of Endymion's are used by one thread at a time; a rate control, an audio player, a simulated
 *    pad, a set of them and a pads handle lock themselves and may be used from any thread, as the programs use
 *    them; Endymion's other calls are safe from any thread. Serenity's cache and device lock themselves; a chain
 *    is one thread's at a time; a lent readback is given back from any thread.
 *  - Nothing unwinds. The library is built to abort on a panic, after writing the crash log the host named.
 *
 * This interface is not stable. Its one version number is matched exactly by the host built from the same commit,
 * and nothing outside the repository may rely on it (EmuSen_RustPlatform.md, section 3.2).
 */
#ifndef EMUSEN_PLATFORM_H
#define EMUSEN_PLATFORM_H

#include <stddef.h>
#include <stdint.h>

#include "emusen_scrape_service.h"

#ifdef __cplusplus
extern "C" {
#endif

#define EMUSEN_PLATFORM_ABI_VERSION 53u

/* Statuses. Zero and above is success: a count or a length. */
#define EMUSEN_PLATFORM_NULL (-1)            /* a null pointer where one was required */
#define EMUSEN_PLATFORM_BAD_STRING (-5)      /* text that is not UTF-8 */
#define EMUSEN_PLATFORM_NOT_SUPPORTED (-256) /* an operation this build does not have */
#define EMUSEN_PLATFORM_IO (-1024)           /* reading or writing failed */
#define EMUSEN_PLATFORM_PARSE (-1025)        /* text that is not JSON as a hand-edited file is read, or not what its model allows */
#define EMUSEN_PLATFORM_NEWER_FILE (-1027)   /* a file of a newer build, in a version this one does not read; since 23 */
/* -1026 and -1029 are kept for later components. */
#define EMUSEN_PLATFORM_DEVICE (-1028)       /* there is no Vulkan device, or one refused a call */
#define EMUSEN_PLATFORM_ABSENT (-1030)       /* what was asked for does not exist; an answer, not a failure */
#define EMUSEN_PLATFORM_NOT_FOUND (-1031)    /* a file or directory that had to exist does not */
#define EMUSEN_PLATFORM_ACCESS (-1032)       /* the system refused access */
#define EMUSEN_PLATFORM_BAD_ARGUMENT (-1033) /* a kind, an operation or a number the call does not know */
#define EMUSEN_PLATFORM_REFUSED (-1034)      /* an operation the rules refuse; an answer, with words for the player */

/* ---- The library ---- */

/* The interface's version. A host refuses a library whose number is not its own and calls nothing else in it. */
uint32_t emusen_platform_abi_version(void);

/* Where a panic is written before the process aborts. The first path given stands. */
int32_t emusen_platform_set_crash_log(const uint8_t *path, size_t path_len);

/* The words for the last failing call on the calling thread. */
int64_t emusen_platform_last_error(uint8_t *out, size_t len);

/*
 * The calling thread's waiting diagnostics: what the C# Galaxia reports through ConfigDiagnostics (a save that
 * could not be written, a file left in place by a migration). Each message is followed by a NUL. They are removed
 * once a buffer has taken them all; a null or short buffer leaves them waiting.
 */
int64_t emusen_platform_diagnostics(uint8_t *out, size_t len);

/* ---- Galaxia: the tree ---- */

/* The directories of the tree (EmuSen_Galaxia.md, section 3; `man hier`). */
#define EMUSEN_GALAXIA_DIR_ROOT 0u            /* ConfigRoot.Directory */
#define EMUSEN_GALAXIA_DIR_SEED 1u            /* ConfigRoot.SeedDirectory; absent outside a Mac bundle */
#define EMUSEN_GALAXIA_DIR_CONFIG 2u          /* ConfigStore.Directory */
#define EMUSEN_GALAXIA_DIR_CONFIG_PREVIOUS 3u /* ConfigStore.PreviousDirectory */
#define EMUSEN_GALAXIA_DIR_CONFIG_LEGACY 4u   /* ConfigStore.LegacyDirectory */
#define EMUSEN_GALAXIA_DIR_HOME 5u            /* DataStore.UsrHome */
#define EMUSEN_GALAXIA_DIR_LOGS 6u
#define EMUSEN_GALAXIA_DIR_SAVES 7u
#define EMUSEN_GALAXIA_DIR_SAVE_STATES 8u
#define EMUSEN_GALAXIA_DIR_LIBRARY 9u
#define EMUSEN_GALAXIA_DIR_SCREENSHOTS 10u
#define EMUSEN_GALAXIA_DIR_ARTWORK 11u
#define EMUSEN_GALAXIA_DIR_MEDIA 12u
#define EMUSEN_GALAXIA_DIR_FIRMWARE 13u
#define EMUSEN_GALAXIA_DIR_SHADERS 14u
#define EMUSEN_GALAXIA_DIR_THEMES 15u
#define EMUSEN_GALAXIA_DIR_CHEATS 16u
#define EMUSEN_GALAXIA_DIR_GAMES 17u          /* a skeleton directory of the shell's tree, not the ROM library */
#define EMUSEN_GALAXIA_DIR_LEGACY_ROOT 18u    /* DataMigration.LegacyRoot */
#define EMUSEN_GALAXIA_DIR_LOG_DEFAULT 19u    /* ErrorLog.DefaultRoot */
#define EMUSEN_GALAXIA_DIR_UNPACKED 20u       /* DataStore.Unpacked: archives unpacked for play */
#define EMUSEN_GALAXIA_DIR_CORES 21u          /* DataStore.Cores: the player's core libraries, since 22 */
#define EMUSEN_GALAXIA_DIR_PACKAGES 22u       /* DataStore.Packages: game packages, a folder per game, since 23 */
#define EMUSEN_GALAXIA_DIR_COMPRESSED 23u     /* DataStore.Compressed: CHDs converted from the library, since 23 */

/* The redirects a test moves. */
#define EMUSEN_GALAXIA_OVERRIDE_CONFIG 0u /* ConfigStore.OverrideDirectory */
#define EMUSEN_GALAXIA_OVERRIDE_DATA 1u   /* DataStore.OverrideDirectory */
#define EMUSEN_GALAXIA_OVERRIDE_LEGACY 2u /* ConfigStore.OverrideLegacyDirectory */
#define EMUSEN_GALAXIA_OVERRIDE_POWER_SUPPLY 3u /* the power_supply tree the battery is read from; since 50 */

/*
 * Names the program's directory (AppContext.BaseDirectory, which a managed host knows and the library cannot
 * find) and .NET's SpecialFolder.ApplicationData, before the tree is first asked for. A null application_data
 * leaves the library to work it out. Returns 0, or 1 when the tree was already computed and the call changed
 * nothing. A host that never calls this gets a tree rooted from the library's own executable.
 */
int32_t emusen_galaxia_init(const uint8_t *base, size_t base_len, const uint8_t *application_data, size_t application_data_len);

/* A directory of the process's tree, by its EMUSEN_GALAXIA_DIR_* number. */
int64_t emusen_galaxia_directory(uint32_t which, uint8_t *out, size_t len);

/* Galaxia's files a front end opens, by number; since 40. Each is named here and nowhere else. */
#define EMUSEN_GALAXIA_FILE_SETTINGS 0u /* AppSettings' file, appsettings.json, in the config directory itself */
#define EMUSEN_GALAXIA_FILE_GAMES 1u    /* games.db, the library's games and records, in the library folder */
#define EMUSEN_GALAXIA_FILE_STATES 2u   /* states.db, the runtime's record of each save state, in the library folder */
#define EMUSEN_GALAXIA_FILE_RECORDS 3u  /* records.db, the C# front end's records, beside states.db */
#define EMUSEN_GALAXIA_FILE_MEDIA 4u    /* media.db, the scraper's store, in the media folder */
#define EMUSEN_GALAXIA_FILE_THEMES 5u   /* themes.db, the installed big-picture themes, in the themes folder */
#define EMUSEN_GALAXIA_FILE_GRAPHICS 6u /* GraphicsConfig's file, graphics.json, in the config directory itself; since 46 */

/* A file of Galaxia's, by its EMUSEN_GALAXIA_FILE_* number, as a path in the process's tree; whether it exists is not asked. */
int64_t emusen_galaxia_file(uint32_t which, uint8_t *out, size_t len);

/* Moves a redirect, by its EMUSEN_GALAXIA_OVERRIDE_* number; a null directory restores the real location. */
int32_t emusen_galaxia_set_override(uint32_t which, const uint8_t *directory, size_t directory_len);

/* A test's scope, never a program's: the config, data and legacy redirects that every call made on the calling thread
 * resolves against, in place of the process's, until the thread is scoped again; all three null return the thread to
 * the process tree. Only the calling thread sees it; the library's own threads (a runtime's sessions, a scrape run, the
 * library tool) never do. Nothing outside EmuSen.WiseMan's tests reaches it (EmuSen_Galaxia.md, section 3.14). */
int32_t emusen_galaxia_thread_scope(const uint8_t *config, size_t config_len, const uint8_t *data, size_t data_len, const uint8_t *legacy, size_t legacy_len);

/* A config file's path; a null category is the config directory itself, else its subdirectory of that name. */
int64_t emusen_galaxia_config_path(const uint8_t *category, size_t category_len, const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/* Where a config file sat before Galaxia. ABSENT when config is redirected and the legacy directory is not. */
int64_t emusen_galaxia_legacy_config_path(const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/* The root a program in `base` would have, with the platform and the home directory as parameters. */
int64_t emusen_galaxia_root_for(const uint8_t *base, size_t base_len, int32_t mac_os, const uint8_t *user_home, size_t user_home_len, uint8_t *out, size_t len);

/* A Mac bundle's Contents directory when `base` is its Contents/MacOS, else ABSENT. */
int64_t emusen_galaxia_bundle_contents_for(const uint8_t *base, size_t base_len, uint8_t *out, size_t len);

/* The skeleton a bundle carries, Contents/Resources/home; ABSENT outside a bundle or when mac_os is 0. */
int64_t emusen_galaxia_seed_directory_for(const uint8_t *base, size_t base_len, int32_t mac_os, uint8_t *out, size_t len);

/* Library/Application Support/EmuSen under a home directory. */
int64_t emusen_galaxia_mac_data_directory_for(const uint8_t *user_home, size_t user_home_len, uint8_t *out, size_t len);

/* Where the tree lived under a root before it collapsed to <root>/home. */
int64_t emusen_galaxia_legacy_root_for(const uint8_t *config_root, size_t config_root_len, uint8_t *out, size_t len);

/* ---- Galaxia: the save library's names (EmuSen_Galaxia.md, section 5) ---- */

#define EMUSEN_GALAXIA_SAVE_SRAM 0u         /* Saves/<console>/<stem>.srm; extra is the console, required */
#define EMUSEN_GALAXIA_SAVE_FLAT_SRAM 1u    /* Saves/<stem>.srm, read to copy across and never written */
#define EMUSEN_GALAXIA_SAVE_STATE 2u        /* <stem>.state for slot 1, <stem>.slotN.state otherwise; extra is the directory override */
#define EMUSEN_GALAXIA_SAVE_RESUME_STATE 3u /* <stem>.resume.state; extra is the directory override */
#define EMUSEN_GALAXIA_SAVE_PICTURE 4u      /* rom is a state's path; the same name with .png */
/* A packaged game's own (EmuSen_GamePackages.md, sections 3.5 and 14; since 25): rom is the package's folder, and <name> its name less the extension. */
/* Since 27, extra is the patch list's save key for a game opened with its patches applied, eight hex digits, and <name>
   is then <name>.patched-<key>; null or empty for the game unpatched (EmuSen_GamePackages.md, section 16). */
#define EMUSEN_GALAXIA_SAVE_PACKAGE_SRAM 5u         /* <package>/saves/<name>.srm */
#define EMUSEN_GALAXIA_SAVE_PACKAGE_STATE 6u        /* <package>/states/<name>.state, or .slotN.state */
#define EMUSEN_GALAXIA_SAVE_PACKAGE_RESUME_STATE 7u /* <package>/states/<name>.resume.state */

/* A save file's path. A null or blank directory override is the tree's own Save States directory. */
int64_t emusen_galaxia_save_path(uint32_t kind, const uint8_t *rom, size_t rom_len, const uint8_t *extra, size_t extra_len, int32_t slot, uint8_t *out, size_t len);

/* ---- Galaxia: files (EmuSen_Galaxia.md, section 4) ---- */

/*
 * A file's bytes. Returns its whole length; `out` holds the file when the length returned is no more than `len`,
 * and otherwise holds nothing to rely on. A null `out` asks the length. ABSENT where there is no file. A file that
 * is there and will not read is IO, with a diagnostic queued.
 */
int64_t emusen_galaxia_file_read(const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/*
 * Writes the bytes to <file>.tmp and renames that over the file, creating the directory first. A reader or a
 * killed process sees the whole old file or the whole new one. Nothing is flushed to the device: this is not a
 * promise against power loss. A failure is IO with a diagnostic queued, and the live file is as it was.
 */
int32_t emusen_galaxia_file_write(const uint8_t *file, size_t file_len, const uint8_t *data, size_t len);

/* A file's MD5, every byte of it, as 32 lower-case hexadecimal digits. */
int64_t emusen_galaxia_rom_md5(const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/*
 * A dump's identity (EmuSen_GamePackages.md, section 3.3; since 23). Hashes cross as the JSON object
 * {"crc32", "md5", "sha1", "size"}, each hash in lower-case hexadecimal. `stop`, when not null, is read before each
 * 64 KiB a hash reads, from whatever thread sets it: nonzero ends the call with EMUSEN_PLATFORM_IO and the words
 * "stopped". A missing file is EMUSEN_PLATFORM_NOT_FOUND, an unreadable one EMUSEN_PLATFORM_IO or _ACCESS.
 */

/* A file's hashes in one read, of `length` bytes from `offset`, fewer where it ends; UINT64_MAX reads to its end. */
int64_t emusen_galaxia_rom_hashes(const uint8_t *file, size_t file_len, uint64_t offset, uint64_t length, const int32_t *stop, uint8_t *out, size_t len);

/* The hashes of bytes the host holds: a system pack's comparable form of a dump, which the library does not make. */
int64_t emusen_galaxia_rom_hashes_of(const uint8_t *data, size_t data_len, uint8_t *out, size_t len);

/*
 * Each track of a cue sheet, its files found beside it as a disc's are, hashed over the bytes emusen_disc_track_spans
 * places it in: a JSON array of {"track", "file", "offset", "crc32", "md5", "sha1", "size"}, "file" as the sheet
 * names it. EMUSEN_PLATFORM_PARSE with words for a sheet that is not one.
 */
int64_t emusen_galaxia_rom_tracks(const uint8_t *sheet, size_t sheet_len, const int32_t *stop, uint8_t *out, size_t len);

/* ---- Galaxia: game packages (EmuSen_GamePackages.md, section 3.3; EmuSen_Galaxia.md, section 3.10; since 23) ---- */

/*
 * A package's manifest, package.json, version 1. A manifest crosses as compact JSON, every member in its place,
 * fields this build does not know included. A text that is not JSON, or JSON the schema refuses, is
 * EMUSEN_PLATFORM_PARSE; a newer major version is EMUSEN_PLATFORM_NEWER_FILE; each with words naming the field.
 */

/* The manifest at `file`, decoded by its byte-order mark, checked; NOT_FOUND, ACCESS or IO for a file that will not read. */
int64_t emusen_galaxia_package_read(const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/* A manifest checked and written at `file` as the bytes emusen_galaxia_package_format gives, atomically; a refused one is not written. */
int32_t emusen_galaxia_package_write(const uint8_t *file, size_t file_len, const uint8_t *manifest, size_t manifest_len);

/* A manifest checked and laid out as it is written: serde_json's indented layout, two spaces, a line feed at the end. */
int64_t emusen_galaxia_package_format(const uint8_t *manifest, size_t manifest_len, uint8_t *out, size_t len);

/*
 * The claim index (EmuSen_GamePackages.md, sections 3.5, 3.6 and 14; since 25). A folder under `packages` holding a
 * package.json is a package and is not looked inside; a manifest's paths are under `library` (AppSettings.RomDirectory,
 * null or blank for none), `compressed`, the package's folder, or absolute. The manifests are the index: nothing else is
 * kept. Paths cross as full paths.
 */

/* {"folders": [every package folder], "packages": [{"folder", "system", "game", "claims": [game, companions, sources]}]}, refused manifests in folders alone. */
int64_t emusen_galaxia_package_index(const uint8_t *packages, size_t packages_len, const uint8_t *library, size_t library_len, const uint8_t *compressed, size_t compressed_len, uint8_t *out, size_t len);

/*
 * What `at` opens as, {"game", "package" | null, "moved"}: a package's folder or manifest opens its game; a file a
 * package claims opens that package's game, or itself where that game is gone; a file whose size and hashes are those
 * of a package's game that is gone is that game moved, and its manifest is rewritten; anything else is itself. A game
 * whose size or time changed is hashed: a different dump is EMUSEN_PLATFORM_IO with words naming both hashes, as is a
 * package whose game is gone and not found by size and hashes in the library.
 */
int64_t emusen_galaxia_package_resolve(const uint8_t *at, size_t at_len, const uint8_t *packages, size_t packages_len, const uint8_t *library, size_t library_len, const uint8_t *compressed, size_t compressed_len, uint8_t *out, size_t len);

/* ---- The library tool (EmuSen_GamePackages.md, sections 4 and 12.3; since 24) ---- */

/*
 * A job of the library tool: the library's disc games converted to CHD by the pinned chdman beside this library, checked
 * again, or listed, on a thread of the library's own. A request and every event are one JSON object each:
 *   request  {"op": "convert" | "check" | "ls", "paths": [library-relative paths], "fast": false, "threads": 0}
 *   events   {"event": "start", ...}, then {"event": "disc", "state": ..., ...} for each disc, then {"event": "end", ...}
 * The fields of each are section 12.3's. The same four calls, with emusen_platform_last_error, are the table of the
 * emusen.library service (Platform/library-tool/include/emusen_library_tool.h) that every shell this library makes is
 * handed, so that the shell's module and Mistress's window run one tool.
 */
typedef struct emusen_tool_job emusen_tool_job;

/* A job started; PARSE with words for a request that is not one. What a job refuses (an unset library, a chdman that is not the pinned one) is its end event's "error". */
int32_t emusen_tool_job_start(const uint8_t *request, size_t len, emusen_tool_job **job);

/* The next event, waiting up to wait_ms for one: its length, copied and taken only when `out` holds all of it; ABSENT when none came in time; 0 once the last was taken. */
int64_t emusen_tool_job_next(emusen_tool_job *job, uint32_t wait_ms, uint8_t *out, size_t len);

/* Asks a job to stop: a running chdman is ended and its partial file removed; the job ends with what it did. */
int32_t emusen_tool_job_stop(emusen_tool_job *job);

/* Stops a job, waits for it to end, and frees it. */
int32_t emusen_tool_job_free(emusen_tool_job *job);

/* ---- Galaxia: mapped files (EmuSen_Galaxia.md, section 3.8) ---- */

typedef struct emusen_galaxia_mapped emusen_galaxia_mapped;

/*
 * Maps a file whole and read-only, reading none of it: its handle in `mapped`. NOT_FOUND, ACCESS or IO with words for
 * a file that cannot be opened or mapped. The bytes stay readable and at one address until emusen_galaxia_unmap; the
 * system reads each part from the medium when it is first touched.
 */
int32_t emusen_galaxia_map(const uint8_t *file, size_t file_len, emusen_galaxia_mapped **mapped);

/* The mapped bytes' length, and their address in `bytes`: null and zero for an empty file. */
int64_t emusen_galaxia_mapped_bytes(const emusen_galaxia_mapped *mapped, const uint8_t **bytes);

/*
 * Advises the system that the `length` bytes of the mapping from `offset` will be read soon, so that it may read them
 * from the medium before they are touched (madvise's WILLNEED; PrefetchVirtualMemory on Windows). The range is clipped
 * to the file. Returns 1 where the system took the advice, 0 where the range holds nothing of the file or the system
 * refused; the call does not wait for the bytes, and the system may read fewer than were asked. No byte changes.
 */
int32_t emusen_galaxia_mapped_advise(const emusen_galaxia_mapped *mapped, uint64_t offset, uint64_t length);

/* Releases the mapping; a null handle is nothing to release. No address it gave may be read afterwards. */
int32_t emusen_galaxia_unmap(emusen_galaxia_mapped *mapped);

/* ---- Scraping (EmuSen_LibraryTools.md, section 8; since 39 its one surface) ---- */

/*
 * Since 39 a front end scrapes through the emusen.scrape service's table (emusen_scrape_service.h), the same table the
 * platform library hands every shell, and opens the process's one scraper here. The config names the media store
 * (media.db in it), games.db (empty for none: a cover chosen from another game, edits and cover lookups need it), the
 * front end's loaded e_sqlite3 (null for the process's own; kept loaded while the platform library holds the scraper or
 * games.db), the program's embedded developer blob or none, the settings' JSON (EmuSen_Backend.md, section 30.3), the
 * systems the build opens (a JSON list of system ids, empty for every system of the table) and, where the front end
 * loads themes, a function answering a system's ES-DE name with the media types its active theme draws, by the
 * length-query idiom, callable from any thread with ctx. games.db and the systems are also what the emusen.games
 * service speaks for (emusen_games_service.h). An open waits for the service's calls in flight, closes the scraper
 * before it and answers the new one's serial, above zero, or a status of emusen_scrape_service.h with its words read
 * through the table's last_error; after a failed open no scraper is open. A close with the serial closes that scraper
 * while it is still the one open (1; 0 when a later open replaced it); a close with 0 closes any. After any open or
 * close the service refuses rather than open a scraper of its own from the settings file, as it does on first use in a
 * process whose front end never opened one.
 */
typedef struct emusen_scraping_config {
    uint32_t size;
    const uint8_t *root; size_t root_len;
    const uint8_t *games_db; size_t games_db_len;
    void *sqlite;
    const uint8_t *embedded; size_t embedded_len;
    const uint8_t *settings; size_t settings_len;
    const uint8_t *systems; size_t systems_len;
    int64_t (*theme_kinds)(void *ctx, const uint8_t *system, size_t len, uint8_t *out, size_t out_len);
    void *ctx;
} emusen_scraping_config;

int64_t emusen_scraping_open(const emusen_scraping_config *config);

int32_t emusen_scraping_close(uint64_t serial);

/* The emusen.scrape table, for a front end; it lives as long as the library is loaded. */
const emusen_scrape_service_v2 *emusen_scraping_service(void);

/*
 * Since 29: the scrape command as data, for a window that fronts it (EmuSen_LibraryTools.md, section 9). The request is
 * {"args": [...], "paths": [...], "sources": bool}, args the words after "scrape" (ls, plan, run, status, progress,
 * wait, cancel, collections), and the answer JSON by the length-query idiom: the games the module chooses with each kind's source,
 * the plan, a started run, the status. The choice is the emusen.scrape module's own, over the same services as a shell's.
 * A failure is a status of emusen_scrape_service.h, its words read through the table's last_error on the same thread.
 */
int64_t emusen_scraping_command(const uint8_t *request, size_t len, uint8_t *out, size_t out_len);

/* ---- Soft patches (EmuSen_GamePackages.md, sections 5.4 and 15; since 26) ---- */

/*
 * The image `image` with the soft patches of the package at `folder` applied, as the runtime hands it to a core: 0 with
 * the bytes held as a mapping in `mapped`, read with emusen_galaxia_mapped_bytes and freed with emusen_galaxia_unmap;
 * 0 with null where the package lists no patch; REFUSED with words naming the patch and both values where one does not
 * apply (another source, a changed patch file, a target that is not the one recorded); IO where the manifest does not
 * read. The package's files are only read.
 */
int32_t emusen_patch_package_image(const uint8_t *folder, size_t folder_len, const uint8_t *image, size_t image_len, emusen_galaxia_mapped **mapped);

/* ---- Galaxia: migration (EmuSen_Galaxia.md, section 3.2) ---- */

#define EMUSEN_GALAXIA_MIGRATE_OWN 0u        /* DataMigration.Run(): the process's own old tree, then its old config */
#define EMUSEN_GALAXIA_MIGRATE_OWN_CONFIG 1u /* DataMigration.RunConfig() */
#define EMUSEN_GALAXIA_MIGRATE_OWN_SEED 2u   /* DataMigration.SeedFromBundle() */
#define EMUSEN_GALAXIA_MIGRATE_BETWEEN 3u    /* DataMigration.Run(source, destination): the four emulator-written directories */
#define EMUSEN_GALAXIA_MIGRATE_TREE 4u       /* every file under source that destination lacks */
#define EMUSEN_GALAXIA_MIGRATE_SEED 5u       /* as TREE, and nothing when source is null */

/*
 * Copies, never moves and never overwrites. Returns how many files were copied; each file that could not be is
 * a diagnostic and is left in place. A directory that cannot be listed is a failing status. The ROM library
 * (Games, Roms) is never copied.
 */
int64_t emusen_galaxia_migrate(uint32_t what, const uint8_t *source, size_t source_len, const uint8_t *destination, size_t destination_len);

/* The old ROM folders under a legacy root that still hold files, each path followed by a NUL. A null root asks about the process's own. */
int64_t emusen_galaxia_remaining_library(const uint8_t *legacy_root, size_t legacy_root_len, uint8_t *out, size_t len);

/* ---- Galaxia: config files (EmuSen_Config_Reference.md, section 2) ---- */

/*
 * A config file is named by its file name and, where a kind of config has many files, a category, which is a
 * subdirectory of the config directory; a null category is the config directory itself. Its path is
 * emusen_galaxia_config_path.
 */

/* Deletes a config file. 1 when it is gone afterwards, whether or not it was there; 0 when its folder is not there or it would not go. */
int32_t emusen_galaxia_config_delete(const uint8_t *category, size_t category_len, const uint8_t *file, size_t file_len);

/*
 * A config file's text, for a host that binds the type itself (a file whose types belong to a frontend). A file
 * that is not there but sits where config was kept before Galaxia is copied in first, never moved, and read from
 * the old place when the copy cannot be made; only a file with no category ever sat there. The bytes are decoded
 * by their byte-order mark, UTF-8 without one, and what is not valid becomes U+FFFD. ABSENT for no file; IO, with
 * the system's words in emusen_platform_last_error, for one that will not read.
 */
int64_t emusen_galaxia_config_read(const uint8_t *category, size_t category_len, const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/* Writes text as a config file: its folder made, the text written to <file>.tmp and renamed over the file. 0 or IO. Null text fails after the folder is made. Nothing is queued as a diagnostic. */
int32_t emusen_galaxia_config_write(const uint8_t *category, size_t category_len, const uint8_t *file, size_t file_len, const uint8_t *text, size_t text_len);

/* ---- Galaxia: the models (EmuSen_Config_Reference.md, section 3) ---- */

/* The config models the library owns the types of; a host's own classes of EmuSen.Galaxia.Models bind what crosses. */
#define EMUSEN_GALAXIA_MODEL_APP_SETTINGS 0u    /* AppSettings, appsettings.json */
#define EMUSEN_GALAXIA_MODEL_AUDIO_CONFIG 1u    /* AudioConfig, audio.json */
#define EMUSEN_GALAXIA_MODEL_GRAPHICS_CONFIG 2u /* GraphicsConfig, graphics.json */
#define EMUSEN_GALAXIA_MODEL_CHEAT_FILE 3u      /* CheatFile, a file of the cheats category */

/* Flags of the calls that read or make a model. */
#define EMUSEN_GALAXIA_MODEL_UPGRADE 1u /* apply the model's own upgrade, as loading settings for use does and reading a file alone does not */

/*
 * A model crosses as a JSON document. Out of the library it is the bound document: compact JSON holding every field
 * the model can set, in the model's order, as serde_json writes it. Into the library it is any JSON the model binds,
 * by the rules of reading a file. A value the model computes and writes but never reads (CheatFileEntry.IsRomPatch
 * and EffectiveWrites) is left out on the way out and ignored on the way in.
 *
 * Reading (EmuSen_RustPlatform.md, section 47.19): comments and a trailing comma are allowed and no other liberty,
 * names match without case, the last of two members wins whole, an unknown member is ignored, a field with no member
 * keeps its value in a new instance, and a text that is empty or not valid Unicode is refused.
 */

/*
 * A model's file as its bound document. The text "null" for a file whose document is null, which is no settings
 * and no error. ABSENT for no file. PARSE or IO for a file that will not load, with the words for the diagnostic
 * in emusen_platform_last_error; the host reports "<path>: <words> Falling back to defaults." and uses defaults.
 */
int64_t emusen_galaxia_model_load(uint32_t model, const uint8_t *category, size_t category_len, const uint8_t *file, size_t file_len, uint32_t flags, uint8_t *out, size_t len);

/*
 * Saves a document as a model's file: the folder is made, the model is written as serde_json's indented layout (two
 * spaces, a line feed between lines), and the bytes are put in place by a rename. A null pointer for the document
 * fails after the folder is made. 0 or IO. Nothing is queued as a diagnostic.
 */
int32_t emusen_galaxia_model_save(uint32_t model, const uint8_t *category, size_t category_len, const uint8_t *file, size_t file_len, const uint8_t *document, size_t document_len);

/* A new instance of a model: every field at its initial value. */
int64_t emusen_galaxia_model_new(uint32_t model, uint32_t flags, uint8_t *out, size_t len);

/* Text bound to a model with no file involved: the bound document, "null" for a document that is null, or PARSE with the words. */
int64_t emusen_galaxia_model_bind(uint32_t model, const uint8_t *text, size_t text_len, uint32_t flags, uint8_t *out, size_t len);

/* A document as the bytes of the model's file. PARSE, with the words, for one that cannot be written (a number JSON has no token for, a cheat with no list of writes). */
int64_t emusen_galaxia_model_format(uint32_t model, const uint8_t *document, size_t document_len, uint8_t *out, size_t len);


/* A model read from any path, as CheatFile.LoadFrom reads one. ABSENT for a file that is missing, unreadable or will not bind; nothing is said of it. */
int64_t emusen_galaxia_model_load_from(uint32_t model, const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/* A document written straight to any path, its folder made first, with no temp file: as CheatFile.SaveTo writes a file the player picked. 0 or IO. */
int32_t emusen_galaxia_model_save_to(uint32_t model, const uint8_t *file, size_t file_len, const uint8_t *document, size_t document_len);

/* The saved cheat lists by name, in the order of StringComparer.OrdinalIgnoreCase, each followed by a NUL. */
int64_t emusen_galaxia_cheat_names(uint8_t *out, size_t len);

/* Whether a cheat list may have this name: 1 or 0. It is checked and never rewritten. */
int32_t emusen_galaxia_cheat_name_valid(const uint8_t *name, size_t name_len);

/*
 * A game's own cheat list, as a frontend keeps it (EmuSen_Config_Reference.md, section 3.4b): its name, then its
 * category, each followed by a NUL; the file is <name>.json in that category. The name is the ROM path's file name
 * without its extension and the category cheats/<console>, each character a file name cannot hold made '_', since
 * neither was typed. A null, blank or unusable console gives the flat category cheats. ABSENT for a null or empty
 * path, or one whose name is blank, "." or "..".
 */
int64_t emusen_galaxia_cheat_game_list(const uint8_t *console, size_t console_len, const uint8_t *rom_path, size_t rom_path_len, uint8_t *out, size_t len);

/* ---- Galaxia: the front end's own settings rows (EmuSen_Galaxia.md, section 3.15; since 45) ---- */

/*
 * The rows a settings screen shows for AppSettings' and GraphicsConfig's keys, as JSON: {"AppSettings": [row, ...],
 * "GraphicsConfig": [...], "GraphicsConfig.Consoles": [...]}, each row in emusen_crystal_settings_schema's shape
 * without "note": {"key", "label", "hint", "kind", "default", "min", "max", "choices", "choice_labels", "group",
 * "shown_with", "locked"}. The same text on every call; PARSE with words only for a build whose rows were committed broken.
 */
int64_t emusen_galaxia_settings_rows(uint8_t *out, size_t len);

/* ---- Galaxia: the machine's battery (EmuSen_RustPlatform.md, section 58; since 50) ---- */

/*
 * The machine's battery, read from the kernel's power_supply class on each call and kept nowhere: its level, 0 to
 * 100, returned, and 1 or 0 for whether it charges written to charging when that is not null. A supply counts when its
 * type is Battery, its scope is not Device (a pad's or a mouse's) and its present is not 0; two or more answer the mean
 * of their levels, charging while none discharges and one charges or is full. ABSENT where the machine has none, or
 * the system has no reader. A null root reads the kernel's own tree; a test names a made-up one.
 */
int32_t emusen_galaxia_battery(const uint8_t *root, size_t root_len, uint8_t *charging);

/* ---- Galaxia: host and process system telemetry (since 51) ---- */

/*
 * A snapshot of host CPU, memory, GPU, storage mounts, and EmuSen process resource usage (CPU, threads, RAM,
 * DRM GPU/VRAM, and cached Galaxia directory sizes) as compact JSON by the length-query idiom. `paths_json` is
 * optional UTF-8 JSON naming directory overrides (`data_store`, `games`, `saves`, etc.); null or empty uses defaults.
 * PARSE with words for invalid JSON.
 */
int64_t emusen_sys_telemetry_snapshot(const uint8_t *paths_json, size_t paths_json_len, uint8_t *out, size_t len);

/* ---- Galaxia: the error log (EmuSen_Settings_Reference.md, section 4.70) ---- */

/*
 * The log's folder: the directory given, else the LogDirectory setting when that folder can be made, else the
 * default. Reading the setting reads appsettings.json; if that will not load, the diagnostic is queued.
 */
int64_t emusen_galaxia_log_root(const uint8_t *directory, size_t directory_len, uint8_t *out, size_t len);

/* Whether a folder is named and can be made: 1 or 0. It is made by the asking. */
int32_t emusen_galaxia_log_usable(const uint8_t *directory, size_t directory_len);

/* A day's file in a root: <root>/emusen_<day>.log. The day is text the caller formatted (yyyyMMdd). */
int64_t emusen_galaxia_log_path(const uint8_t *root, size_t root_len, const uint8_t *day, size_t day_len, uint8_t *out, size_t len);

/*
 * One entry as text: "<stamp> <level> [<area>] <message>", then "    context: <context>" when the context is not
 * blank, then a fault's text with each line indented by four. A null area is empty; a null message is NULL. A
 * line break inside the message or the context is
 * replaced so that each stays on its line. The stamp is text the caller formatted, so the library holds no clock
 * and no calendar. The host may redact the text before it appends it.
 */
int64_t emusen_galaxia_log_format(const uint8_t *stamp, size_t stamp_len, const uint8_t *level, size_t level_len, const uint8_t *area, size_t area_len, const uint8_t *message, size_t message_len,
                                  const uint8_t *context, size_t context_len, const uint8_t *fault, size_t fault_len, uint8_t *out, size_t len);

/*
 * Appends an entry to a day's file (emusen_galaxia_log_path). On the first append of a process the folder's day
 * files last written more than 14 days before `now_unix_ms` are removed. A file of 8 MB takes nothing more; the
 * entry that would fill it is written with one last notice after it. 1 when the entry was written, 0 when it was
 * not, for any reason: a log that cannot be written is never a second fault. A null entry is one the host could
 * not put into UTF-8; it fails where C# fails with such text, at the write, after the pruning and with the file made.
 */
int32_t emusen_galaxia_log_append(const uint8_t *file, size_t file_len, const uint8_t *stamp, size_t stamp_len, int64_t now_unix_ms, const uint8_t *entry, size_t entry_len);

/* Lets the next append prune again; for a test. */
int32_t emusen_galaxia_log_reset(void);

/* ---- Galaxia: "Did you mean ...?" (EmuSen_Config_Reference.md, section 6) ---- */

#define EMUSEN_GALAXIA_SUGGEST_HINT 0u    /* the end of a sentence: " Did you mean 'x'?", or nothing */
#define EMUSEN_GALAXIA_SUGGEST_NEAREST 1u /* the nearest names, each followed by a NUL */

/* How far apart two names are: edits counted in characters, a swap of two neighbours counting once, case ignored. */
int32_t emusen_galaxia_suggest_distance(const uint8_t *a, size_t a_len, const uint8_t *b, size_t b_len);

/* The candidates nearest a name that matched none of them. The candidates are given each followed by a NUL. */
int64_t emusen_galaxia_suggest(uint32_t what, const uint8_t *typed, size_t typed_len, const uint8_t *candidates, size_t candidates_len, int32_t max, uint8_t *out, size_t len);

/* ---- Disc sets: emusen-disc's set module (EmuSen_CoreAPI_Extensions.md, section 2.3) ---- */

/*
 * The files a cue sheet's FILE lines name, in the sheet's order, each followed by a NUL: what a host passes beside the
 * sheet as files EMUSEN_FILE_MEDIA + n. EMUSEN_PLATFORM_PARSE with words for a sheet that is not one.
 */
int64_t emusen_disc_companions(const uint8_t *sheet, size_t sheet_len, uint8_t *out, size_t len);

/* The discs an .m3u lists, each followed by a NUL: one path a line, blank lines and # comments skipped. */
int64_t emusen_disc_playlist(const uint8_t *list, size_t list_len, uint8_t *out, size_t len);

/* The .sbi a disc's LibCrypt patches are looked for in beside an image: the image's stem with .sbi. */
int64_t emusen_disc_sbi_beside(const uint8_t *image, size_t image_len, uint8_t *out, size_t len);

/*
 * Each track of a cue sheet as a byte range of its file, as a JSON array of {"track", "file", "offset", "length"}:
 * "file" the FILE line's position, "offset" the track's first INDEX in bytes, "length" up to the next track in the
 * same file or null to the file's end; a WAVE file's one track is the whole file. EMUSEN_PLATFORM_PARSE with words for
 * a sheet that is not one, or a WAVE file naming several tracks. Since 23.
 */
int64_t emusen_disc_track_spans(const uint8_t *sheet, size_t sheet_len, uint8_t *out, size_t len);

/* ---- The packs' code: emusen-systems (EmuSen_Backend.md, sections 5, 12 and 13; the table is emusen_crystal_systems') ---- */

/*
 * The libretro cores EmuSen hosts, libretro-cores.tsv, as one compact JSON array, one object a core in the list's order,
 * each with the keys stem, systems (a list of system ids), upstream, licence, renderer ("software" or "vulkan") and
 * default_for (the systems it is the default engine of ahead of a native core), in that order. By the length-query
 * idiom. EMUSEN_PLATFORM_PARSE with words only for a library built from a broken list. Since 30.
 */
int64_t emusen_systems_libretro_cores(uint8_t *out, size_t len);

/*
 * The save media's format modules. A medium is named by its id in the table's media; one no module reads is ABSENT.
 * Images are the caller's for the call; a null image with no length is an empty one. Each answer is by the
 * length-query idiom, and an edited image is as long as the one it was made from, so a buffer of that length takes it
 * in one call. A refusal is EMUSEN_PLATFORM_REFUSED with the words for the player; a damaged directory that reaches
 * outside the image is BAD_ARGUMENT, where the C# module threw.
 */

/* Every medium's module as a JSON array of objects with the keys id, length (the file's), capacity and unit (the medium's own: block, page). */
int64_t emusen_systems_media(uint8_t *out, size_t len);

/* A medium's listing as a JSON object with the keys formatted, saves (each id, title, units, game or null, damaged), free and problem (words or null). */
int64_t emusen_systems_media_read(const uint8_t *id, size_t id_len, const uint8_t *image, size_t image_len, uint8_t *out, size_t len);

/* `to` with the save named `save` on `from` copied onto it. */
int64_t emusen_systems_media_copy(const uint8_t *id, size_t id_len, const uint8_t *from, size_t from_len, const uint8_t *save, size_t save_len,
                                  const uint8_t *to, size_t to_len, uint8_t *out, size_t len);

/* `image` with the save named `save` deleted as the console's own manager deletes. */
int64_t emusen_systems_media_delete(const uint8_t *id, size_t id_len, const uint8_t *image, size_t image_len, const uint8_t *save, size_t save_len,
                                    uint8_t *out, size_t len);

/* A formatted blank of the medium. */
int64_t emusen_systems_media_format(const uint8_t *id, size_t id_len, uint8_t *out, size_t len);

/* Each system's code as a JSON array in the table's order: id, and whether it has a recogniser (recognises), an OpenVGDB rule (openvgdb) and a header reader (header). */
int64_t emusen_systems_code(uint8_t *out, size_t len);

/*
 * A system's recogniser over the first bytes of a file, the host having asked for `asked` of them (`head` is shorter
 * where the file is): its claim as a JSON object with the keys system, serial and region (each a word or null), or
 * null. Where it must read more first, it returns 0 with `need` set to the bytes it reads from the file's start, which
 * the host reads and asks again; otherwise `need` is 0. ABSENT for a system not in the table.
 */
int64_t emusen_systems_recognise(const uint8_t *system, size_t system_len, const uint8_t *head, size_t head_len, uint64_t asked, uint64_t *need,
                                 uint8_t *out, size_t len);

/*
 * The decision among the systems that take a file's extension. The request is a JSON object: file (its name), folder
 * (the name of the folder it is in, or null), candidates (each id, name and esde) and claims (each at, the candidate's
 * place, with system, serial and region). The answer is a JSON object: system (an id or null), recognition and reason
 * (words or null). PARSE for a request that is not one.
 */
int64_t emusen_systems_route(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);

/* The bytes of a file OpenVGDB hashed for the system; ABSENT where they are the file's own. */
int64_t emusen_systems_openvgdb(const uint8_t *system, size_t system_len, const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/*
 * A cartridge's header as a JSON object, from the first bytes of an image of `length` bytes (a reader reads within the
 * first 4 KiB): the NES's mapper, prg_banks, chr_banks, battery, trainer, nes20, trust and mirroring, or the Game Boy's
 * type, board, rom_banks, ram_length, battery, timer, rumble and cgb_flag; or refused (invalid or unsupported) with
 * words. ABSENT for a system with no header reader.
 */
int64_t emusen_systems_header(const uint8_t *system, size_t system_len, const uint8_t *head, size_t head_len, uint64_t length, uint8_t *out, size_t len);

/* ---- The packs' debugger code: emusen-systems (EmuSen_Backend.md, section 13.5) ---- */

/*
 * One instruction of `processor` (6502, sm83, vr4300 or, since interface 19, rsp) from its bytes (a MIPS processor's
 * one big-endian word) fetched at `pc`, as a JSON object: length, mnemonic, operands and reference (an object with kind, Call, Read or Write, and
 * target; or null). For the two 8-bit processors the reference is classified from `operand` as their C# classifiers
 * took it; a MIPS processor's from its word, the RSP's an IMEM or DMEM offset. ABSENT for another processor.
 */
int64_t emusen_systems_disassemble(const uint8_t *processor, size_t processor_len, const uint8_t *code, size_t code_len, int32_t pc, int32_t operand,
                                   uint8_t *out, size_t len);

/* The name of the board an iNES mapper number means, as the NES pack names it; ABSENT for a number it names none for. */
int64_t emusen_systems_board_name(int32_t mapper, uint8_t *out, size_t len);

/*
 * One debugger view of a system's. The request is a JSON object: system (nes, snes, since interface 19 n64, since 21
 * gb and gbc), view
 * (palettes, palette_swatch, tile_sheet, stride, tilemap_entry, tile_pixels, vectors; the SNES's also dma_channels,
 * dma_destination, symbol_names, symbol, summary; the N64's disassemble with space, address and count, instruction with
 * space, address and word, physical with address, summary with registers and, since interface 20, the VI unit's as vi;
 * since interface 21 the Game Boy's palettes, palette_swatch, tile_sheet, stride, max_sprites, tilemap_entry,
 * tile_pixels, vectors, dma_destination, sprites, audio_channels with mutes, dma_channels, physical with address,
 * summary), spaces (each name, size and side_effects) and what the view takes (space, address,
 * bpp, register, name, registers as name and value, and since interface 21 units, each name, kind and registers). `tape` holds the bytes the host has read for the request so far,
 * in the order asked. The answer is an envelope: the JSON's length as four little-endian bytes, the JSON, then any
 * bytes (a picture's RGBA, a tile's 64 pixels). The JSON is either need, a list of runs (space, address, length) the
 * host reads byte by byte in that order and appends to `tape` before calling again, or the view's answer. ABSENT for a
 * system or view there is not; PARSE for a request that is not one.
 */
int64_t emusen_systems_view(const uint8_t *request, size_t request_len, const uint8_t *tape, size_t tape_len, uint8_t *out, size_t len);

/* ---- The file services: emusen-firmware, emusen-savemedia, emusen-cheats (EmuSen_Backend.md, section 15). Since interface 16. ---- */

/*
 * Firmware (EmuSen_Firmware.md, section 2). A request is a JSON object: file (the canonical name), size, alternates
 * (names), parts (split forms, each a list of names) and, since interface 18, md5 (the lower-case MD5s of the images
 * accepted whatever their name, EmuSen_Firmware.md section 7). Folders are a list of full paths, searched first to last.
 */
/* In: {"setting": the FirmwareDirectory value or null, "home": the player's home, "store": home/Firmware}. Out: folders,
 * state (Unset, Usable, Missing, Relative or File), path, written and problem. A refused or absent value's line is queued
 * for emusen_platform_diagnostics once, and again only when the value changes. */
int64_t emusen_firmware_folders(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* In: {"request", "folders"}. Out: an envelope, the JSON's length as four little-endian bytes, the JSON (folder, names,
 * lengths, content), then each part's bytes in order; content is true when the file was recognised by its MD5.
 * ABSENT when no folder holds the image. */
int64_t emusen_firmware_find(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* In: {"request", "folders"}. Out: found (folder, names, whole, content; or null), each file opened and measured but not read,
 * and wrong (the first folder with a file of the canonical name and another size, looked for only when nothing is found). */
int64_t emusen_firmware_locate(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/*
 * The cheat files and the player's cheat database (EmuSen_Cheats.md; `man cheat`). A cheat crosses as {desc, enabled,
 * kind (RamPoke or RomPatch), writes}, each write {space, address, value, width, type, bit (or null), big_endian,
 * repeat, repeat_address, repeat_value}, as emusen_crystal_cheat_decode writes one.
 */
/* A .cht text read: {"text", "codec", "space", "patch"}, each codec an emusen_crystal_cheat_codec_list id or null. Since 48
 * "path" may name a file read as Galaxia reads a text file in place of "text", and "system", a systems table id, the
 * system's pair of codecs and its cheat space in place of the other three, as a session of it reads one; a system the
 * table does not hold is BAD_ARGUMENT, and one it holds with no codecs reads with none. Out: {"cheats", "skipped",
 * "file", "left_out"}, file (since 48) the cheats as a game's own list, the CheatFile model's document
 * (EMUSEN_GALAXIA_MODEL_CHEAT_FILE), each cheat in order, and left_out (since 48) how many cheats the list refused and
 * left out of it. BAD_ARGUMENT where a codec's index fell outside its code, which the C# let escape. */
int64_t emusen_cheats_parse(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* Since 48. Where the libretro cheat database is downloaded from, as the session table's DB_UPDATE fetches it. */
#define EMUSEN_CHEATS_DATABASE_URL "https://buildbot.libretro.com/assets/frontend/cheats.zip"
/* Since 48. A cheat database's archive, downloaded by the host (emusen_net_download_*), installed under directory: each
 * .cht entry written into <directory>.part beside it (cleared first of what a stopped install left), every file of the
 * installed database the archive does not replace kept in it, and the two folders then swapped by rename through
 * <directory>.old. Each of those two folders carries a mark file the install writes; a folder of either name without
 * it was not made by an install and is never removed, renamed or written into: the call is REFUSED, with words naming
 * the folder, and the database stays as it was. An install that fails before the swap, or is stopped before this call,
 * leaves the installed database as it was; one stopped between the swap's two renames is put back by the next install.
 * Out: {"installed", "skipped"}. PARSE for bytes that are no zip the reader takes; NOT_FOUND, ACCESS or IO where a
 * folder could not be read or made or a rename failed. The length query installs and the fill with the same archive and folder takes its
 * answer. */
int64_t emusen_cheats_install(const uint8_t *zip, size_t zip_len, const uint8_t *directory, size_t directory_len, uint8_t *out, size_t len);
/* Cheats written as a .cht text: {"cheats": [...]}. */
int64_t emusen_cheats_write(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* A database scanned from its folder once, and never changed after, so any thread may ask it; null for a path that is
 * not UTF-8. A folder that is absent or cannot be listed whole holds no files. Opaque to the host. */
typedef struct emusen_cheats_database emusen_cheats_database;
emusen_cheats_database *emusen_cheats_database_open(const uint8_t *directory, size_t directory_len);
void emusen_cheats_database_free(emusen_cheats_database *db);
/* Every file, in the database's order: [[system, game, path], ...]. */
int64_t emusen_cheats_database_entries(const emusen_cheats_database *db, uint8_t *out, size_t len);
/* {"op": "systems"} gives [[system, count], ...]; {"op": "games", "system", "filter"} and {"op": "find", "text",
 * "limit"} give the files' places in the entries' list, in order. */
int64_t emusen_cheats_database_query(const emusen_cheats_database *db, const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* A prune's plan: {"keep": [...]}. Out: {"removing": [{system, path, files, bytes}], "keeping", "reason" (or null)}. */
int64_t emusen_cheats_prune_plan(const emusen_cheats_database *db, const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* A plan applied inside its folder: {"directory", "removing": [{system, path}]}. Out: {"removed", "failed": [...]}. */
int64_t emusen_cheats_prune_apply(const uint8_t *request, size_t request_len, uint8_t *out, size_t len);
/* ---- The HTTP client: emusen-net (EmuSen_Backend.md, section 16). Since interface 17. ---- */

/*
 * A GET whose body is held whole, as .NET's HttpClient.GetByteArrayAsync makes it: its redirects (50 at most, never
 * from https to http), one timeout over the whole call, a request no byte answered sent again three times, certificates
 * checked against the system's own store, and .NET's words for every failure. It runs on a thread of the library's own;
 * the host drains its progress and waits for its end, and nothing calls the host back. Opaque to the host.
 */
typedef struct emusen_net_download emusen_net_download;
#define EMUSEN_NET_RUNNING 0
#define EMUSEN_NET_DONE 1
#define EMUSEN_NET_FAILED 2
#define EMUSEN_NET_CANCELLED 3
/* In: {"url", "timeout_ms" (null for none), "test_roots"}. test_roots is a PEM text of roots trusted beside the system's,
 * for a host's tests against a server of their own; no setting reaches it. Null for a request that is not one, with the
 * words in emusen_platform_last_error. Freed with emusen_net_download_free, which leaves a fetch still running to end
 * on its own. */
emusen_net_download *emusen_net_download_start(const uint8_t *request, size_t request_len);
void emusen_net_download_free(emusen_net_download *d);
/* Where it stands, an EMUSEN_NET_ value; the body's bytes so far, and its length, -1 until an answer gives one. Either
 * pointer may be null. */
int32_t emusen_net_download_progress(const emusen_net_download *d, uint64_t *received, int64_t *total);
/* Waits up to timeout_ms for the end, and says where it stands. */
int32_t emusen_net_download_wait(const emusen_net_download *d, uint32_t timeout_ms);
/* Ends it for the host now: it stands cancelled at once, and its fetch stops at its next read. */
void emusen_net_download_cancel(const emusen_net_download *d);
/* The body of one that is done; ABSENT otherwise. */
int64_t emusen_net_download_body(const emusen_net_download *d, uint8_t *out, size_t len);
/* Why one that failed or was cancelled gave no body: {"kind", "message", "inner", "status"}, kind one of status,
 * timeout, ended, unanswered, tls, connect, resolve, invalid, limit, cancelled, url, scheme and other, message and
 * inner .NET's words; ABSENT otherwise. */
int64_t emusen_net_download_failure(const emusen_net_download *d, uint8_t *out, size_t len);

/*
 * A save medium's lock (EmuSen_SaveMedia.md, section 3.5): <file>.lock, locked with flock while held and removed with
 * the last handle, holding the holder's words and the process's id. Within the process shared handles may hold one file
 * together; a file another process or an unshared handle holds is refused.
 */
/* A handle above zero, or zero when the file is held. */
uint64_t emusen_galaxia_medium_lock_take(const uint8_t *file, size_t file_len, const uint8_t *holder, size_t holder_len, int32_t shared);
/* 1 when the handle was held, 0 when it was let go already. */
int32_t emusen_galaxia_medium_lock_release(uint64_t handle);
/* The latest holder's words in this process, "another program" for a lock held elsewhere; ABSENT when no one holds it. */
int64_t emusen_galaxia_medium_lock_holder(const uint8_t *file, size_t file_len, uint8_t *out, size_t len);

/* ---- Endymion: the logic half (EmuSen_Audio_Sync.md, sections 1 to 3; EmuSen_Input.md, sections 7 and 8) ---- */

/*
 * A call that changes a handle and makes output (samples, or changes for the core) takes the caller's buffer and
 * returns the whole count. When the buffer holds it all it is filled; otherwise the output waits in the handle and
 * the matching *_take copies it, so that a call that changes state is never made twice to learn its length. Output
 * not taken is dropped by the next call that makes some.
 */

typedef struct emusen_endymion_resampler emusen_endymion_resampler;
typedef struct emusen_endymion_rate emusen_endymion_rate;
typedef struct emusen_endymion_router emusen_endymion_router;

/* A phase-continuous linear resampler for interleaved stereo: LinearResampler. */
emusen_endymion_resampler *emusen_endymion_resampler_new(void);
int32_t emusen_endymion_resampler_free(emusen_endymion_resampler *resampler);
int32_t emusen_endymion_resampler_reset(emusen_endymion_resampler *resampler);

/*
 * Resamples `len` samples by `ratio` output frames per input frame: the count of samples made. A ratio of zero or
 * below is BAD_ARGUMENT, with the words "Resample ratio must be positive."; a ratio that is NaN or infinite is
 * BAD_ARGUMENT too, with "Resample ratio must be finite.", where the C# takes it and never returns.
 */
int64_t emusen_endymion_resampler_run(emusen_endymion_resampler *resampler, const int16_t *input, size_t len, double ratio, int16_t *out, size_t cap);
int64_t emusen_endymion_resampler_take(emusen_endymion_resampler *resampler, int16_t *out, size_t cap);

/* Absorbs clock drift by resampling, never by discarding: DynamicRateControl. */
emusen_endymion_rate *emusen_endymion_rate_new(int32_t target_queued_frames);
int32_t emusen_endymion_rate_free(emusen_endymion_rate *rate);
int32_t emusen_endymion_rate_reset(emusen_endymion_rate *rate);

#define EMUSEN_ENDYMION_RATE_TARGET_QUEUED_FRAMES 0u /* a whole number of frames, given as a double */
#define EMUSEN_ENDYMION_RATE_MAX_DEVIATION 1u
#define EMUSEN_ENDYMION_RATE_SHEDDING_ENTRY_FACTOR 2u
#define EMUSEN_ENDYMION_RATE_SHEDDING_EXIT_FACTOR 3u
#define EMUSEN_ENDYMION_RATE_NOMINAL_RATIO 4u

int32_t emusen_endymion_rate_set(emusen_endymion_rate *rate, uint32_t which, double value);

/* A rate control's whole state. The caller sets `size`; one smaller than this struct is refused. */
typedef struct emusen_endymion_rate_state {
    uint32_t size;
    int32_t target_queued_frames;
    int32_t shedding_events;
    uint32_t is_shedding;
    int64_t total_input_frames;
    int64_t total_output_frames;
    double max_deviation;
    double shedding_entry_factor;
    double shedding_exit_factor;
    double nominal_ratio;
    double last_ratio;
} emusen_endymion_rate_state;

int32_t emusen_endymion_rate_read(emusen_endymion_rate *rate, emusen_endymion_rate_state *out);

/* The ratio a queue of `queued_frames` calls for. */
int32_t emusen_endymion_rate_compute(emusen_endymion_rate *rate, int32_t queued_frames, double *out);

/* One batch of samples against the queue's fill: the count of samples to hand the device; none while shedding. A null input sets the last ratio and is NULL. */
int64_t emusen_endymion_rate_process(emusen_endymion_rate *rate, const int16_t *input, size_t len, int32_t queued_frames, int16_t *out, size_t cap);
int64_t emusen_endymion_rate_take(emusen_endymion_rate *rate, int16_t *out, size_t cap);

/*
 * Every player's pad and the keyboard routed to the game's controller ports: PortRouter. The router reads no
 * device: the host reads each pad and hands the reading in, and the router answers with the changes to make to the
 * core, in the order the C# makes them: each port past the first's controller, then for each port the buttons that
 * changed in PadButton's order and every read axis in the order the reset gave them.
 */
emusen_endymion_router *emusen_endymion_router_new(void);
int32_t emusen_endymion_router_free(emusen_endymion_router *router);

#define EMUSEN_ENDYMION_ROUTER_KEYBOARD_PLAYER 0u          /* 1-based; settable */
#define EMUSEN_ENDYMION_ROUTER_MIRROR_PLAYER1_TO_PLAYER2 1u /* 0 or 1; settable */
#define EMUSEN_ENDYMION_ROUTER_PORTS 2u
#define EMUSEN_ENDYMION_ROUTER_PLAYERS_READ 3u             /* the players a poll reads: the ports, at most eight */
#define EMUSEN_ENDYMION_ROUTER_AXES 4u                     /* how many axes the reset gave */

int32_t emusen_endymion_router_get(emusen_endymion_router *router, uint32_t which);
int32_t emusen_endymion_router_set(emusen_endymion_router *router, uint32_t which, int32_t value);

#define EMUSEN_ENDYMION_CHANGE_CONNECTED 0u /* a port past the first holds a controller (on) or not */
#define EMUSEN_ENDYMION_CHANGE_BUTTON 1u    /* which is a PadButton, held (on) or let go */
#define EMUSEN_ENDYMION_CHANGE_AXIS 2u      /* which is a PadAxis, its value in value */

typedef struct emusen_endymion_change {
    uint32_t kind;
    int32_t port;
    uint32_t which;
    uint32_t on;
    double value;
} emusen_endymion_change;

/* A game just started: its ports and the axes it reads, by PadAxis, with nothing held and nothing sent. */
int32_t emusen_endymion_router_reset(emusen_endymion_router *router, int32_t ports, const uint32_t *axes, size_t count);

/* The game's ports changed in number: a port taken away lets go of its buttons. */
int64_t emusen_endymion_router_resize(emusen_endymion_router *router, int32_t ports, emusen_endymion_change *out, size_t cap);

/*
 * The pads as read, then every change. `held` has a mask by PadButton for each of `players` players from player 1;
 * `axes` has, for each player in turn, the value of each axis the reset gave. `keyboard` is a mask by PadControl of
 * the keys held; `seated` a mask of the players, from bit 0 for player 1, whose pad the game may hear: seated,
 * connected or kept, and not cut off by the interface's first-controller-only setting.
 */
int64_t emusen_endymion_router_poll(emusen_endymion_router *router, const uint16_t *held, size_t players, const double *axes, size_t axes_len, uint32_t keyboard, uint32_t seated,
                                    emusen_endymion_change *out, size_t cap);

/* Every change with the pads as last read, as after a key went down or up. */
int64_t emusen_endymion_router_send(emusen_endymion_router *router, uint32_t keyboard, uint32_t seated, emusen_endymion_change *out, size_t cap);
int64_t emusen_endymion_router_take(emusen_endymion_router *router, emusen_endymion_change *out, size_t cap);

/* Whether a player's pad held a button at the last poll: 1 or 0. */
int32_t emusen_endymion_router_pad_held(emusen_endymion_router *router, int32_t player, uint32_t button);

/* Whether a port holds a controller, given the seated mask as for a poll: 1 or 0. */
int32_t emusen_endymion_router_connected(emusen_endymion_router *router, int32_t port, uint32_t seated);

/*
 * Which pad is which player: PlayerSlots's rules over the eight seats as the host holds them. A seat is empty, or
 * a pad connected or gone with SDL's GUID and the device path; a null path is no path, which is not an empty one.
 */
#define EMUSEN_ENDYMION_SEAT_EMPTY 0u
#define EMUSEN_ENDYMION_SEAT_OPEN 1u
#define EMUSEN_ENDYMION_SEAT_CLOSED 2u

typedef struct emusen_endymion_seat {
    uint32_t state;
    const uint8_t *guid;
    size_t guid_len;
    const uint8_t *path;
    size_t path_len;
} emusen_endymion_seat;

/* The seat a pad just connected takes: its own reserved one by GUID and path, else by GUID, else the lowest with no pad connected. The player it becomes, or 0. */
int32_t emusen_endymion_slots_seat(const emusen_endymion_seat *seats, const uint8_t *guid, size_t guid_len, const uint8_t *path, size_t path_len);

/*
 * A pad seated as `from` (0 for none) moved to `player` (0 for none): trading seats with whoever held it, or out of
 * every seat. 1 when the seats changed, with `out` holding them: -1 for an empty seat, 0 to 7 for the pad that was
 * in that seat, 8 for the pad moved. 0 when nothing changed. A player outside 0 to 8 is BAD_ARGUMENT.
 */
int32_t emusen_endymion_slots_move(const emusen_endymion_seat *seats, uint32_t mover_open, int32_t from, int32_t player, int32_t *out);

/* Lets go of a reservation: 1 when there was one, 0 otherwise. */
int32_t emusen_endymion_slots_forget(const emusen_endymion_seat *seats, int32_t player);

/* The highest player with a pad seated, connected or reserved; 0 for none. */
int32_t emusen_endymion_slots_highest(const emusen_endymion_seat *seats);

/* The pad's rules, PadControls, for the parity tests: an axis from its reading and the controls held as a mask by PadControl; two directions combined; a console's bindable controls. */
int32_t emusen_endymion_pad_resolve(uint32_t axis, double analog, uint32_t held, double *out);
int32_t emusen_endymion_pad_combine(double analog, uint32_t negative, uint32_t positive, double *out);
int64_t emusen_endymion_pad_controls_for(const uint32_t *buttons, size_t buttons_len, const uint32_t *axes, size_t axes_len, uint32_t *out, size_t cap);

/* ---- Endymion: the binding files (EmuSen_Input.md, section 5.2); since 40 ---- */

/* The four files, in the config directory, by number. */
#define EMUSEN_ENDYMION_BINDINGS_KEYS 0u     /* keybindings.json: by console, a pad control to a keyboard key */
#define EMUSEN_ENDYMION_BINDINGS_GAMEPAD 1u  /* gamepadbindings.json: by console, and by player past the first, a pad control to a gamepad input */
#define EMUSEN_ENDYMION_BINDINGS_PROFILES 2u /* gamepadprofiles.json: by console, named sets of gamepad maps by player */
#define EMUSEN_ENDYMION_BINDINGS_HOTKEYS 3u  /* hotkeybindings.json: an emulator action to a keyboard key */

/*
 * A model crosses as compact JSON. A map's members are words, written by name and read by name in any case or by number:
 * PadControl, PadButton, SDL3's gamepad buttons as `SDL_GamepadButton` names them without its prefix (South, DPadUp),
 * Avalonia's key names (Return, OemPeriod) and the actions (FastForward, Rewind, SaveState, LoadState, TogglePause,
 * ToggleFullscreen, ExitToLibrary, Screenshot, ToggleBigPicture, FrameAdvance).
 *   KEYS:     {"<console>": {"<control>": "<key>", ...}, ...}
 *   GAMEPAD:  {"Consoles": {"<console>": {"<button>": "<gamepad button>", ...}}, "Players": {"<console>": {"<player>": {...}}}}
 *   PROFILES: {"<console>": {"Default": "<profile>" or null, "Profiles": {"<name>": {"<player>": {...}}}, "Games": {"<game>": "<profile>"} or null}}
 *   HOTKEYS:  {"<action>": "<key>", ...}
 */

/*
 * A file's model as a program starts with it. consoles is the console names the program knows, each followed by a NUL,
 * for KEYS and GAMEPAD: each is given its defaults, then the file's maps replace them, a file from before consoles giving
 * its one map to each; a map read from a file written before a control existed gains that control's default where its
 * key is free. A profile is kept only by the profiles' rules. A file that will not read gives what no file gives, with
 * "<path>: <words> Falling back to defaults." queued as a diagnostic.
 */
int64_t emusen_endymion_bindings_load(uint32_t which, const uint8_t *consoles, size_t consoles_len, uint8_t *out, size_t len);

/* Saves a model, any JSON it binds by the rules of reading a file, as its file in serde's spelling, through a temp file and a rename. 0, PARSE or IO. */
int32_t emusen_endymion_bindings_save(uint32_t which, const uint8_t *document, size_t document_len);

/* One map at its defaults: a console's keys, a console's gamepad buttons, or the hotkeys. BAD_ARGUMENT for PROFILES. */
int64_t emusen_endymion_bindings_defaults(uint32_t which, uint8_t *out, size_t len);

/*
 * Since 43 (widened to 24 PadControls in 52). The gamepad input each PadControl is bound to for a player (1 to 8) of a
 * console, SDL's button number (0..26), trigger/stick code (30..39), or -1 for none, into up to cap values of out (out
 * holds at least 24 ints), by the profiles' rules: the game's own profile where it names one that exists (the game known
 * by its file's name without the extension), else the console's chosen profile, else the console's maps; a player with no
 * map of their own plays with player 1's. game is the game's path, or null. The files are read as load reads them, a file
 * that will not read queued as a diagnostic. Returns the count of PadControls (24), or a negative error code.
 */
int64_t emusen_endymion_bindings_bound(const uint8_t *console, size_t console_len, int32_t player, const uint8_t *game, size_t game_len, int32_t *out,
                                       size_t cap);

/*
 * Since 43. Which map a player (1 to 8) of a console plays with, by the rules bound uses, as
 * {"profile":"<name>","mapPlayer":<n>} by the length query: the profile, in its own spelling, and the player whose map
 * it is in that profile (the player's own, else 1). profile names the profile to look in (any case; one the console
 * lacks is Default), or null for the one that applies to game, the game's path or null. gamepad and profiles are the
 * GAMEPAD and PROFILES models as load gives them; a null one is read from its file as load reads it. PARSE for a model
 * that will not read, BAD_ARGUMENT for a player.
 */
int64_t emusen_endymion_bindings_choose(const uint8_t *gamepad, size_t gamepad_len, const uint8_t *profiles, size_t profiles_len, const uint8_t *console,
                                        size_t console_len, int32_t player, const uint8_t *game, size_t game_len, const uint8_t *profile,
                                        size_t profile_len, uint8_t *out, size_t len);

/*
 * Since 47. The name a game is known by in a console's profiles (PROFILES' Games): its file's name without the extension,
 * from its path, by the length query. Approved by the tester (R-20261111-113), so no front end keeps its own copy of the rule.
 */
int64_t emusen_endymion_bindings_game_key(const uint8_t *path, size_t path_len, uint8_t *out, size_t len);

/*
 * Since 47. Each PadControl as the binding files name it, in PadControl's order, by the length query, as
 * [{"word":"B","button":0},...,{"word":"LeftStickUp","axis":1,"toward":-1},...]: a button's PadButton, or the PadAxis a
 * stick's direction pushes and which way (-1 toward the axis's low end). Approved by the tester (R-20261111-113), so a page
 * naming controls by the core's buttons and axes finds the word a file binds a key to.
 */
int64_t emusen_endymion_bindings_controls(uint8_t *out, size_t len);

/* ---- Endymion: the device half (EmuSen_Audio_Sync.md, section 7; EmuSen_Input.md, sections 4 and 8) ---- */

/*
 * SDL3 is the host's: it lends the handle its loader returned, once, and the library calls the same SDL through it,
 * so both share its subsystems, hints and devices. Nothing that needs SDL is made before it is lent; such a call
 * returns null, or NOT_SUPPORTED. The library never closes it.
 */
int32_t emusen_endymion_sdl_lend(void *handle);

/* A hint as the lent SDL has it; ABSENT when unset. */
int64_t emusen_endymion_sdl_hint(const uint8_t *name, size_t name_len, uint8_t *out, size_t cap);

/*
 * Simulated pads, which a test presses and plugs into a set in a real pad's place: SimulatedPad and SimulatedPads.
 * A set holds its own reference to each pad plugged in, and a pads handle its own to its set, so either may be
 * freed while the other is in use.
 */
typedef struct emusen_endymion_sim_pad emusen_endymion_sim_pad;
typedef struct emusen_endymion_sim_set emusen_endymion_sim_set;

/* A pad named "Simulated pad", with no GUID of its own, at `path` (null for none). */
emusen_endymion_sim_pad *emusen_endymion_sim_pad_new(const uint8_t *path, size_t path_len);
int32_t emusen_endymion_sim_pad_free(emusen_endymion_sim_pad *pad);

#define EMUSEN_ENDYMION_SIM_PAD_NAME 0u /* never null */
#define EMUSEN_ENDYMION_SIM_PAD_GUID 1u /* null: the MD5 of the name, as the model's */
#define EMUSEN_ENDYMION_SIM_PAD_PATH 2u

int32_t emusen_endymion_sim_pad_set_text(const emusen_endymion_sim_pad *pad, uint32_t which, const uint8_t *value, size_t len);
int64_t emusen_endymion_sim_pad_text(const emusen_endymion_sim_pad *pad, uint32_t which, uint8_t *out, size_t cap);

#define EMUSEN_ENDYMION_SIM_PAD_PLAYER_INDEX 0u /* the player number SDL was last asked to light, or -1 */
#define EMUSEN_ENDYMION_SIM_PAD_KIND 1u         /* SDL_GamepadType */
#define EMUSEN_ENDYMION_SIM_PAD_VENDOR_PRODUCT 2u /* the USB vendor in the high sixteen bits, the product in the low; 0 for none */
#define EMUSEN_ENDYMION_SIM_PAD_RUMBLE 3u /* read only, since 33: the motors as last driven, the strong one's level in the high sixteen bits, the weak one's in the low */

int32_t emusen_endymion_sim_pad_set(const emusen_endymion_sim_pad *pad, uint32_t which, int32_t value);
int32_t emusen_endymion_sim_pad_get(const emusen_endymion_sim_pad *pad, uint32_t which, int32_t *out);

/* Presses (`down` 1) or releases (0) an SDL_GamepadButton; any other `down` lets go of every button and axis. */
int32_t emusen_endymion_sim_pad_press(const emusen_endymion_sim_pad *pad, int32_t button, uint32_t down);
/* -1 to 1 for a stick, 0 to 1 for a trigger, kept as SDL's sixteen bits: clamped, scaled by 32767 and rounded half to even. */
int32_t emusen_endymion_sim_pad_set_axis(const emusen_endymion_sim_pad *pad, int32_t axis, double value);
int32_t emusen_endymion_sim_pad_held(const emusen_endymion_sim_pad *pad, int32_t button);
int32_t emusen_endymion_sim_pad_axis(const emusen_endymion_sim_pad *pad, int32_t axis);

emusen_endymion_sim_set *emusen_endymion_sim_set_new(void);
int32_t emusen_endymion_sim_set_free(emusen_endymion_sim_set *set);

/* Plugs a pad in: its id, from 1. Pulling one out removes it from under every id it was plugged in as. */
int64_t emusen_endymion_sim_set_connect(const emusen_endymion_sim_set *set, const emusen_endymion_sim_pad *pad);
int32_t emusen_endymion_sim_set_disconnect(const emusen_endymion_sim_set *set, const emusen_endymion_sim_pad *pad);

#define EMUSEN_ENDYMION_SIM_SET_FIRST 0u        /* the first attached pad's id, 0 for none */
#define EMUSEN_ENDYMION_SIM_SET_OPEN_HANDLES 1u
#define EMUSEN_ENDYMION_SIM_SET_OPENS 2u
#define EMUSEN_ENDYMION_SIM_SET_CLOSES 3u
#define EMUSEN_ENDYMION_SIM_SET_INITIALIZED 4u

int64_t emusen_endymion_sim_set_get(const emusen_endymion_sim_set *set, uint32_t which);
int64_t emusen_endymion_sim_set_attached(const emusen_endymion_sim_set *set, uint32_t *out, size_t cap);

/* The set as a device layer, IPadDevices, for a host's own manager: `handle` an opened pad's, `arg` an id, a button, an axis or an index. */
#define EMUSEN_ENDYMION_DEVICE_INIT 0u
#define EMUSEN_ENDYMION_DEVICE_QUIT 1u
#define EMUSEN_ENDYMION_DEVICE_OPEN 2u /* the handle, 0 for none */
#define EMUSEN_ENDYMION_DEVICE_CLOSE 3u
#define EMUSEN_ENDYMION_DEVICE_IS_ATTACHED 4u
#define EMUSEN_ENDYMION_DEVICE_CHANGED 5u /* 1 once for each batch of pads plugged or pulled */
#define EMUSEN_ENDYMION_DEVICE_UPDATE 6u
#define EMUSEN_ENDYMION_DEVICE_BUTTON 7u
#define EMUSEN_ENDYMION_DEVICE_AXIS 8u
#define EMUSEN_ENDYMION_DEVICE_KIND 9u
#define EMUSEN_ENDYMION_DEVICE_LABEL 10u
#define EMUSEN_ENDYMION_DEVICE_SET_PLAYER_INDEX 11u
#define EMUSEN_ENDYMION_DEVICE_VENDOR_PRODUCT 12u /* as SIM_PAD_VENDOR_PRODUCT */
#define EMUSEN_ENDYMION_DEVICE_RUMBLE 13u /* since 33: `arg` as SIM_PAD_RUMBLE */

int64_t emusen_endymion_sim_set_call(const emusen_endymion_sim_set *set, uint32_t op, uint64_t handle, int32_t arg);

#define EMUSEN_ENDYMION_DEVICE_NAME 0u
#define EMUSEN_ENDYMION_DEVICE_GUID 1u
#define EMUSEN_ENDYMION_DEVICE_PATH 2u

int64_t emusen_endymion_sim_set_text(const emusen_endymion_sim_set *set, uint32_t op, uint64_t handle, uint8_t *out, size_t cap);

/*
 * Every connected pad, opened, hot-plugged and let go, and read through the stick and trigger rules: GamepadManager's
 * device bookkeeping and ConnectedPad. Seating is the host's: a start, a poll or a change of devices returns the
 * pads opened and closed, in order, and the host seats each opened one and lights the players. A pad is known by a
 * key from 1, kept after it closes so that it is still known by name.
 */
typedef struct emusen_endymion_pads emusen_endymion_pads;

typedef struct emusen_endymion_pad_event {
    uint32_t kind;     /* 0 opened, 1 closed */
    uint32_t announce; /* for an opened pad: 0 for one present at start, which the host does not announce */
    uint64_t key;
} emusen_endymion_pad_event;

#define EMUSEN_ENDYMION_DEVICES_SDL 0u       /* SDL's pads; `only`, when not null, the ids it shows */
#define EMUSEN_ENDYMION_DEVICES_SIMULATED 1u /* `set`'s pads */

/* The pads on a device layer, not yet started; null when SDL is not lent or the devices are not given. */
emusen_endymion_pads *emusen_endymion_pads_new(uint32_t kind, const emusen_endymion_sim_set *set, const uint32_t *only, size_t only_len);

/* Frees the handle. One not closed first leaves its pads and devices open to the process's end, as a C# manager never disposed did. */
int32_t emusen_endymion_pads_free(emusen_endymion_pads *pads);

int64_t emusen_endymion_pads_start(const emusen_endymion_pads *pads, emusen_endymion_pad_event *out, size_t cap);
/* A poll is ABSENT while the devices have not started, when the C# poll does nothing and raises nothing. */
int64_t emusen_endymion_pads_poll(const emusen_endymion_pads *pads, emusen_endymion_pad_event *out, size_t cap);

/* Shows SDL's pads of these ids alone from the next start or poll, or all for a null `only`: a test's, so that it opens SDL's virtual pads and none on the desk. */
int32_t emusen_endymion_pads_show_only(const emusen_endymion_pads *pads, const uint32_t *only, size_t only_len);

/* The devices brought up to date; the host calls it after seating what a poll opened, as the C# poll ends. */
int32_t emusen_endymion_pads_update(const emusen_endymion_pads *pads);
int64_t emusen_endymion_pads_use(const emusen_endymion_pads *pads, uint32_t kind, const emusen_endymion_sim_set *set, const uint32_t *only, size_t only_len, emusen_endymion_pad_event *out, size_t cap);
int64_t emusen_endymion_pads_take(const emusen_endymion_pads *pads, emusen_endymion_pad_event *out, size_t cap);
int32_t emusen_endymion_pads_close_all(const emusen_endymion_pads *pads);

/* The open pads' keys, first controller first. */
int64_t emusen_endymion_pads_open(const emusen_endymion_pads *pads, uint64_t *out, size_t cap);

#define EMUSEN_ENDYMION_PADS_ID 0u
#define EMUSEN_ENDYMION_PADS_IS_OPEN 1u
#define EMUSEN_ENDYMION_PADS_KIND 2u
#define EMUSEN_ENDYMION_PADS_RAW_PRESSED 3u  /* arg: an SDL_GamepadButton */
#define EMUSEN_ENDYMION_PADS_AXIS_VALUE 4u   /* arg: an SDL_GamepadAxis; SDL's sixteen bits */
#define EMUSEN_ENDYMION_PADS_LABEL 5u        /* arg: an SDL_GamepadButton; 0 for none */
#define EMUSEN_ENDYMION_PADS_FRONTEND_COUNT 6u
#define EMUSEN_ENDYMION_PADS_STARTED 7u
#define EMUSEN_ENDYMION_PADS_ANY_PRESSED 8u  /* the first SDL button held on a pad the interface reads, -1 for none */
#define EMUSEN_ENDYMION_PADS_LAST_RESCAN 9u  /* .NET ticks since the handle was made */
#define EMUSEN_ENDYMION_PADS_VENDOR_PRODUCT 10u /* as SIM_PAD_VENDOR_PRODUCT; read while open, the last reading once closed; under Steam Input, the controller behind the virtual pad */
#define EMUSEN_ENDYMION_PADS_FAMILY 11u /* since 41: the printing on the pad's buttons, EMUSEN_ENDYMION_FAMILY_*; SDL's type first, the pad's name where SDL does not know */
#define EMUSEN_ENDYMION_PADS_HELD 12u   /* since 47: what the pad holds, a bit for each SDL_GamepadButton by its number and the HELD_*_TRIGGER bits; 0 for a pad not open */
#define EMUSEN_ENDYMION_HELD_LEFT_TRIGGER 0x40000000u  /* PADS_HELD's bit for the left trigger past half its travel, as the game hears L2 */
#define EMUSEN_ENDYMION_HELD_RIGHT_TRIGGER 0x80000000u /* and the right, R2 */

#define EMUSEN_ENDYMION_FAMILY_GENERIC 0u     /* not known: a front end draws the buttons by position */
#define EMUSEN_ENDYMION_FAMILY_XBOX 1u
#define EMUSEN_ENDYMION_FAMILY_PLAYSTATION 2u
#define EMUSEN_ENDYMION_FAMILY_NINTENDO 3u

int64_t emusen_endymion_pads_get(const emusen_endymion_pads *pads, uint64_t key, uint32_t which, int32_t arg);

#define EMUSEN_ENDYMION_PADS_GUID 0u
#define EMUSEN_ENDYMION_PADS_PATH 1u /* ABSENT for none */
#define EMUSEN_ENDYMION_PADS_NAME 2u

int64_t emusen_endymion_pads_text(const emusen_endymion_pads *pads, uint64_t key, uint32_t which, uint8_t *out, size_t cap);

#define EMUSEN_ENDYMION_AXIS_RAW 0u /* by SDL_GamepadAxis, -1 to 1 */
#define EMUSEN_ENDYMION_AXIS_PAD 1u /* by PadAxis, zero below the analog deadzone */

int32_t emusen_endymion_pads_axis(const emusen_endymion_pads *pads, uint64_t key, uint32_t which, uint32_t axis, double *out);

/* A PadButton as the game hears it on the pad: the stick for the d-pad, a trigger past half for L2 and R2, else `bound`, the player's SDL button, or -1 for none. */
int32_t emusen_endymion_pads_pressed(const emusen_endymion_pads *pads, uint64_t key, uint32_t button, int32_t bound);
int32_t emusen_endymion_pads_set_player_index(const emusen_endymion_pads *pads, uint64_t key, int32_t index);
/* Since 33: drives an open pad's motors, `strong` the low-frequency one, for 100 ms, each call replacing the last; a closed pad is left alone. */
int32_t emusen_endymion_pads_rumble(const emusen_endymion_pads *pads, uint64_t key, uint16_t strong, uint16_t weak);

#define EMUSEN_ENDYMION_SETTING_FIRST_CONTROLLER_ONLY 0u /* flags: nonzero is true */
#define EMUSEN_ENDYMION_SETTING_STICK_AS_DPAD 1u
#define EMUSEN_ENDYMION_SETTING_STICK_DEADZONE 2u
#define EMUSEN_ENDYMION_SETTING_LEFT_STICK_IS_ANALOG 3u
#define EMUSEN_ENDYMION_SETTING_ANALOG_DEADZONE 4u

int32_t emusen_endymion_pads_set_setting(const emusen_endymion_pads *pads, uint32_t which, double value);
int32_t emusen_endymion_pads_setting(const emusen_endymion_pads *pads, uint32_t which, double *out);

/* Whether a rescan is due at `now` after one at `last`, in .NET ticks: a second apart. */
int32_t emusen_endymion_pads_rescan_due(int64_t now, int64_t last);

/*
 * The game's sound to SDL's default playback device, or since 32 one chosen by name: AudioPlayer. The rate control is the host's, made by
 * emusen_endymion_rate_new and lent to each call; the player sets its target when the device opens. Disposing closes
 * the device and lets go of SDL's audio, and may be done more than once, as the C#'s Dispose may; freeing one never
 * disposed leaves its device open to the process's end.
 */
typedef struct emusen_endymion_audio emusen_endymion_audio;

emusen_endymion_audio *emusen_endymion_audio_new(emusen_endymion_rate *rate, int32_t sample_rate, int32_t target_latency_ms, int32_t buffer_frames);
int32_t emusen_endymion_audio_free(emusen_endymion_audio *audio);
int32_t emusen_endymion_audio_dispose(emusen_endymion_audio *audio);

/* Interleaved stereo at `sample_rate`; a new rate reopens the device. A null `samples` does nothing. BAD_ARGUMENT for a ratio the rate control refuses. */
int32_t emusen_endymion_audio_submit(emusen_endymion_audio *audio, emusen_endymion_rate *rate, const int16_t *samples, size_t len, int32_t sample_rate);

#define EMUSEN_ENDYMION_AUDIO_QUEUED_FRAMES 0u
#define EMUSEN_ENDYMION_AUDIO_AVAILABLE 1u
#define EMUSEN_ENDYMION_AUDIO_SAMPLE_RATE 2u

int64_t emusen_endymion_audio_get(const emusen_endymion_audio *audio, uint32_t which);
int32_t emusen_endymion_audio_set_volume(emusen_endymion_audio *audio, float volume);
float emusen_endymion_audio_volume(const emusen_endymion_audio *audio);

/* Since 32: SDL's playback devices, each name followed by a NUL (SDL's names hold none), in SDL's order; empty where
 * SDL's audio does not start. */
int64_t emusen_endymion_audio_device_list(uint8_t *out, size_t len);

/* Since 32: the device the player plays on, by a name the list gave; a null or empty name is the system default. An
 * open device reopens at its rate, and the rate control is reset. ABSENT where no device has the name: the system
 * default plays, and emusen_platform_last_error's words say so. */
int32_t emusen_endymion_audio_device_set(emusen_endymion_audio *audio, emusen_endymion_rate *rate, const uint8_t *name, size_t len);

/* The interface's short sounds on a stream of their own, opened by the first: UiSoundPlayer. */
typedef struct emusen_endymion_ui emusen_endymion_ui;

emusen_endymion_ui *emusen_endymion_ui_new(void);
int32_t emusen_endymion_ui_free(emusen_endymion_ui *ui);
int32_t emusen_endymion_ui_dispose(emusen_endymion_ui *ui);

#define EMUSEN_ENDYMION_UI_PLAY 0u    /* replaces the sound still playing */
#define EMUSEN_ENDYMION_UI_PRELOAD 1u /* decodes and keeps it */

int32_t emusen_endymion_ui_sound(emusen_endymion_ui *ui, uint32_t which, const uint8_t *key, size_t key_len);
int32_t emusen_endymion_ui_remember(emusen_endymion_ui *ui, const uint8_t *key, size_t key_len, const uint8_t *samples, size_t samples_len);

/* Since 34: the device the interface's sounds play on, by a name emusen_endymion_audio_device_list gave, as the game's
 * player has it; a null or empty name is the system default. An open stream is let go and the next sound opens it on the
 * new device. ABSENT where no device has the name: the system default plays. */
int32_t emusen_endymion_ui_set_device(emusen_endymion_ui *ui, const uint8_t *name, size_t len);

#define EMUSEN_ENDYMION_UI_IS_OPEN 0u
#define EMUSEN_ENDYMION_UI_QUEUED 1u /* bytes */

int64_t emusen_endymion_ui_get(const emusen_endymion_ui *ui, uint32_t which);
int32_t emusen_endymion_ui_set_volume(emusen_endymion_ui *ui, float volume);
float emusen_endymion_ui_volume(const emusen_endymion_ui *ui);

/* A WAV file as 48 kHz stereo 32-bit float: ABSENT when SDL cannot read it. Bytes that do not fit wait on this thread for emusen_endymion_ui_decode_take. */
int64_t emusen_endymion_ui_decode(const uint8_t *path, size_t path_len, uint8_t *out, size_t cap);
int64_t emusen_endymion_ui_decode_take(uint8_t *out, size_t cap);

/* ---- Serenity: presets, sources, the compiler, reflection and the cache (EmuSen_Serenity.md, sections 7 to 9) ---- */

/*
 * SQLite is the host's: it lends the handle its own binding loaded, once, so that the process holds one SQLite, and
 * nothing is cached before it is lent (such a call returns null). Shaderc, since 35, the library finds itself at its
 * first compile: beside the program, then in its runtimes/<rid>/native folder, then by the system's loader; a host
 * that has Shaderc loaded may lend it first instead. `path` names the file it came from when the host can (null when
 * it cannot); the compiler's identity carries that file's SHA-256. A compile with no Shaderc found is NOT_SUPPORTED,
 * with the places tried. The library never closes either.
 */
int32_t emusen_serenity_shaderc_lend(void *handle, const uint8_t *path, size_t path_len);
int32_t emusen_serenity_sqlite_lend(void *handle);

/*
 * A call of Serenity's that makes a document or bytes returns the whole length and fills the buffer when it holds
 * all of it; otherwise the result waits on the calling thread and this copies it, so that no file is read and no
 * stage compiled twice to learn a length. A result not taken is dropped by the next such call on the thread.
 */
int64_t emusen_serenity_take(uint8_t *out, size_t cap);

/* The compiler's identity, which a cache's keys carry: the library's digest, its SPIR-V version, this binding and the options. */
int64_t emusen_serenity_compiler_identity(uint8_t *out, size_t cap);

/*
 * A .slangp preset read through its #reference chain, and a .slang source with its includes in place: each a JSON
 * document. A float is its 32 bits as a number, so that a NaN or an infinity crosses whole. A reader that fails
 * answers with a document too: {"fail": "not_found" | "invalid_data" | "argument" | "denied" | "io", "message",
 * and "file" or "parameter" where the C# exception carries one}.
 *
 * Preset: {"path", "passes": [{"shader", "alias", "linear", "wrap" (0 clamp to border, 1 clamp to edge, 2 repeat,
 * 3 mirrored repeat), "type_x" and "type_y" (0 source, 1 viewport, 2 absolute), "scale_x", "scale_y", "float",
 * "srgb", "mipmap", "mod"}], "textures": [{"name", "path", "linear", "wrap", "mipmap"}], "parameters": [[key, bits]]}.
 * Source: {"path", "vertex", "fragment", "name", "format", "parameters": [{"id", "description", "initial",
 * "minimum", "maximum", "step"}]}.
 */
int64_t emusen_serenity_preset_load(const uint8_t *path, size_t path_len, uint8_t *out, size_t cap);
int64_t emusen_serenity_source_load(const uint8_t *path, size_t path_len, uint8_t *out, size_t cap);

/* In: {"sources": [[parameter, ...], ...], "overrides": [[id, bits], ...]}. Out: the parameters merged, first declaration winning. PARSE for any other input. */
int64_t emusen_serenity_parameters_merge(const uint8_t *input, size_t input_len, uint8_t *out, size_t cap);

#define EMUSEN_SERENITY_STAGE_VERTEX 0u
#define EMUSEN_SERENITY_STAGE_FRAGMENT 1u

/* A stage's Vulkan GLSL to SPIR-V, unoptimised, for Vulkan 1.1: its length in bytes. PARSE for a stage that does not compile, with "<name> (<Stage>) does not compile:" and Shaderc's own words after it. */
int64_t emusen_serenity_compile(const uint8_t *source, size_t source_len, uint32_t stage, const uint8_t *name, size_t name_len, uint8_t *out, size_t cap);

/*
 * What a stage's SPIR-V binds: {"uniforms" and "push": null or {"binding", "size", "members": [{"name", "offset",
 * "size"}]}, "samplers": [{"name", "binding"}]}, or {"fail": "not_spirv" | "index" | "range" | "endless",
 * "message"} for a module that is not well formed. The merge takes {"vertex": reflection, "fragment": reflection}.
 */
int64_t emusen_serenity_reflect(const uint8_t *spirv, size_t spirv_len, uint8_t *out, size_t cap);
int64_t emusen_serenity_reflect_merge(const uint8_t *input, size_t input_len, uint8_t *out, size_t cap);

/* The module with the inputs no function reads left out of its entry points; ABSENT when there is nothing to leave out. BAD_ARGUMENT for an entry point whose name runs to its end. */
int64_t emusen_serenity_without_unread_inputs(const uint8_t *spirv, size_t spirv_len, uint8_t *out, size_t cap);

/*
 * Compiled SPIR-V kept in SQLite: SpirvCache. The file, its schema and its user_version are the C#'s, so either
 * opens what the other wrote. A handle is always made: a file that cannot be used leaves the cache off, with why,
 * and everything is compiled. It locks itself, and compiles outside its lock. `identity` null is the lent Shaderc's.
 */
typedef struct emusen_serenity_cache emusen_serenity_cache;

emusen_serenity_cache *emusen_serenity_cache_new(const uint8_t *path, size_t path_len, int64_t limit, const uint8_t *identity, size_t identity_len);
int32_t emusen_serenity_cache_free(emusen_serenity_cache *cache);

/* Lets go of the database; the cache still compiles, and its counts stay to be read. */
int32_t emusen_serenity_cache_close(const emusen_serenity_cache *cache);

/* A stage's SPIR-V from the cache, or compiled and kept; `now` is Unix seconds, for the row's last use. PARSE as emusen_serenity_compile. */
int64_t emusen_serenity_cache_compile(const emusen_serenity_cache *cache, const uint8_t *source, size_t source_len, uint32_t stage, const uint8_t *name, size_t name_len, int64_t now, uint8_t *out, size_t cap);

#define EMUSEN_SERENITY_CACHE_WORKING 0u
#define EMUSEN_SERENITY_CACHE_HITS 1u
#define EMUSEN_SERENITY_CACHE_MISSES 2u
#define EMUSEN_SERENITY_CACHE_STORED 3u
#define EMUSEN_SERENITY_CACHE_DAMAGED 4u
#define EMUSEN_SERENITY_CACHE_SKIPPED 5u
#define EMUSEN_SERENITY_CACHE_EVICTED 6u
#define EMUSEN_SERENITY_CACHE_TOUCH_AFTER 7u /* seconds a row's use must be old before a hit writes it again */

int64_t emusen_serenity_cache_get(const emusen_serenity_cache *cache, uint32_t which);
int32_t emusen_serenity_cache_set_touch_after(const emusen_serenity_cache *cache, int64_t seconds);

/* Why the cache is off; ABSENT while it works. */
int64_t emusen_serenity_cache_problem(const emusen_serenity_cache *cache, uint8_t *out, size_t cap);

/* The key a compile is kept under, 32 bytes: SHA-256 over the format's name, the identity, the stage, the file name and the text, each with its length before it. */
int32_t emusen_serenity_cache_key(const uint8_t *identity, size_t identity_len, const uint8_t *source, size_t source_len, uint32_t stage, const uint8_t *name, size_t name_len, uint8_t *out);

#define EMUSEN_SERENITY_CLASS_SPACE 0u /* \s and char.IsWhiteSpace */
#define EMUSEN_SERENITY_CLASS_WORD 1u  /* \w */

/* Whether a UTF-16 code unit is in a class the readers use, for a test that holds each to .NET's own answer. */
int32_t emusen_serenity_text_class(uint32_t which, uint32_t unit);

#define EMUSEN_SERENITY_NUMBER_FLOAT 0u   /* float.TryParse, NumberStyles.Float, invariant */
#define EMUSEN_SERENITY_NUMBER_INTEGER 1u /* int.TryParse, NumberStyles.Integer, invariant */

/* A number as the readers parse one: 1 with its 32 bits in `out`, 0 for text that is not one. */
int32_t emusen_serenity_parse_number(uint32_t which, const uint8_t *text, size_t text_len, uint32_t *out);

/* ---- Serenity: the Vulkan device and the chain (EmuSen_Serenity.md, sections 7.4, 9 and 10) ---- */

/*
 * One Vulkan device with a graphics queue: SlangVulkan. `name` picks the device whose name holds it, whatever its
 * case (null or empty for any), a discrete one before an integrated one before a virtual one. With `validate`, the
 * Khronos layer is loaded with synchronisation validation, for a test. Null when there is none, and the words are
 * the C#'s report of why. The handle locks itself: a chain may be built on one thread while another draws.
 *
 * Closing lets go of the device, which is destroyed once no chain and no lent readback made on it is left; the
 * handle stays, to be asked what the layer said to the end, until it is freed.
 */
typedef struct emusen_serenity_device emusen_serenity_device;

emusen_serenity_device *emusen_serenity_device_new(const uint8_t *name, size_t name_len, int32_t validate);
int32_t emusen_serenity_device_close(const emusen_serenity_device *device);
int32_t emusen_serenity_device_free(emusen_serenity_device *device);
int64_t emusen_serenity_device_name(const emusen_serenity_device *device, uint8_t *out, size_t cap);

/* The same device, with the extensions a host's own renderer needs enabled, Vulkan's names separated by spaces:
 * `instance` on the instance and `device` on the device, so that the host can adopt both (EmuSen_Qt.md section 1.8).
 * Null when one is not offered, with words that name it. Since interface 42. */
emusen_serenity_device *emusen_serenity_device_new_for(const uint8_t *name, size_t name_len, int32_t validate, const uint8_t *instance, size_t instance_len, const uint8_t *device, size_t device_len);

/* What the validation layer has said of the device's calls, on whatever thread: each finding followed by a NUL, removed once a buffer has taken them all. */
int64_t emusen_serenity_device_findings(const emusen_serenity_device *device, uint8_t *out, size_t cap);

#define EMUSEN_SERENITY_RAW_INSTANCE 0u /* the VkInstance */
#define EMUSEN_SERENITY_RAW_DEVICE 1u   /* the VkDevice */
#define EMUSEN_SERENITY_RAW_PHYSICAL 2u /* the VkPhysicalDevice, since interface 42 */
#define EMUSEN_SERENITY_RAW_QUEUE 3u    /* the graphics VkQueue, index 0 of its family, since interface 42 */
#define EMUSEN_SERENITY_RAW_QUEUE_FAMILY 4u /* that queue's family, since interface 42 */

/* Vulkan's own handle, for a caller that makes a call of its own on it; zero for a closed device. The device's queue is
 * the library's: a host that adopted the device (emusen_serenity_device_new_for) submits to it too, only from the one
 * thread that makes every chain call that submits, and nothing else does (EmuSen_Qt.md section 1.8). */
uint64_t emusen_serenity_device_raw(const emusen_serenity_device *device, uint32_t which);

/* The device's UUID into `uuid` (16 bytes); 1 when it can export images and semaphores as opaque file descriptors, 0 when it cannot (EmuSen_DevicePicture.md, sections 2 and 4). Since interface 11. */
int32_t emusen_serenity_device_identity(const emusen_serenity_device *device, uint8_t *uuid);

/*
 * An image a chain's picture is presented in, for a compositor to import (EmuSen_DevicePicture.md, section 4): RGBA8,
 * in the device's own tiling or, with SHOWN_LINEAR, row after row, its memory not dedicated, exported as an opaque file descriptor with two binary semaphores, `ready`
 * (signalled when a picture has been copied in) and `free` (for the compositor to signal when it has taken it). The
 * three descriptors are the caller's, to hand on or close; `size` is set by the caller. Null when the device cannot
 * export. Freeing waits for the device to finish with it. Since interface 11.
 */
typedef struct emusen_serenity_shown emusen_serenity_shown;

typedef struct {
    uint32_t size;
    int32_t width, height;
    int32_t memory_fd;
    uint64_t memory_bytes;
    int32_t ready_fd, free_fd;
} emusen_serenity_shown_info;

#define EMUSEN_SERENITY_SHOWN_LINEAR 1u /* laid out row after row, not in the device's own tiling */

emusen_serenity_shown *emusen_serenity_shown_new(const emusen_serenity_device *device, int32_t width, int32_t height, uint32_t flags, emusen_serenity_shown_info *out);
int32_t emusen_serenity_shown_free(emusen_serenity_shown *shown);

/*
 * The device lent to a core through the core ABI (EmuSen_CoreAPI.md, section 6.29; EmuSen_DevicePicture.md, section
 * 17): `out` is filled as the core ABI's emusen_device_lend is, the loader's vkGetInstanceProcAddr as an integer, a
 * queue the core alone submits to, the family of the host's intake queue and the lend's own timeline `done`; `size`
 * is set by the caller. Null when the device has no timeline semaphores or too few queues. One lend for each core
 * machine, freed after the machine. Since interface 11.
 */
typedef struct emusen_serenity_lend emusen_serenity_lend;

typedef struct {
    uint32_t size;
    uint32_t api_version;
    uint64_t get_instance_proc_addr;
    uint64_t instance, physical_device, device;
    uint32_t queue_family, queue_index, host_queue_family, reserved;
    uint64_t done;
} emusen_serenity_lend_info;

emusen_serenity_lend *emusen_serenity_lend_new(const emusen_serenity_device *device, emusen_serenity_lend_info *out);

/* The core's picture as emusen_core_frame_device answered it, copied on the intake queue once `ready` reaches
 * `value`, `done` then signalled with it: 1 when taken, 0 for a value not newer than the last, a status otherwise.
 * Called on the thread that runs the machine. */
int32_t emusen_serenity_lend_take(const emusen_serenity_lend *lend, uint64_t buffer, uint64_t offset, int32_t width, int32_t height, int32_t stride, uint64_t ready, uint64_t value);

/* Waits for every copy taken, so that nothing of the core's is read; called before the machine is freed. */
int32_t emusen_serenity_lend_settle(const emusen_serenity_lend *lend);
int32_t emusen_serenity_lend_free(emusen_serenity_lend *lend);

/*
 * A bench's probe (EmuSen_Serenity.md, section 8.1). While it is on, each phase of a chain's calls and each
 * submission's timestamps wait to be taken, in order, a submission's device marks before its WAITED. A phase's
 * value is nanoseconds since the call that turned the probe on returned; a device mark's is nanoseconds since its
 * submission began. Points: -1 and -2 a submission's two ends and 0 upward the end of each pass, on the device;
 * 1 submitted, 2 waited, 10 and 11 a frame's taking, 20 a render's beginning, 21 bound, 22 run, 23 copied.
 */
#define EMUSEN_SERENITY_MARK_PHASE 0u
#define EMUSEN_SERENITY_MARK_GPU 1u

typedef struct {
    uint32_t kind;
    int32_t point;
    double value;
} emusen_serenity_mark;

int32_t emusen_serenity_device_probe(const emusen_serenity_device *device, int32_t on);

/* The marks' count, copied and removed when `out` holds them all. */
int64_t emusen_serenity_device_marks(const emusen_serenity_device *device, emusen_serenity_mark *out, size_t cap);

/*
 * A preset built on a device: SlangChain. `preset` is the document emusen_serenity_preset_load answers with; each
 * stage is compiled through `cache` (null for none), with `now` in Unix seconds for a row's last use; `builders`
 * passes are built at a time, and one or fewer builds them in order and stops at the first that fails. Null when
 * it cannot be built: a document of why then waits for emusen_serenity_take, a reader's or a reflection's as above,
 * or {"fail": "compile" | "device" | "overflow", "message"} for a stage that does not compile, a Vulkan call that
 * failed, or a history too deep to count. Nothing waits when the failure is the call's own.
 *
 * A chain is used by one thread at a time. Its lookup images are not read by the library: the host decodes each
 * and hands its pixels over, by its place in the preset's textures, before the first render.
 */
typedef struct emusen_serenity_chain emusen_serenity_chain;

emusen_serenity_chain *emusen_serenity_chain_new(const emusen_serenity_device *device, const uint8_t *preset, size_t preset_len, const emusen_serenity_cache *cache, int64_t now, int32_t builders);
int32_t emusen_serenity_chain_free(emusen_serenity_chain *chain);

/* Every parameter the passes declare, with the preset's value as its default where it gives one: the array emusen_serenity_parameters_merge answers with. */
int64_t emusen_serenity_chain_parameters(const emusen_serenity_chain *chain, uint8_t *out, size_t cap);

/* A lookup image's pixels, RGBA8, a row after a row. BAD_ARGUMENT for fewer bytes than its size says. */
int32_t emusen_serenity_chain_lut(const emusen_serenity_chain *chain, uint32_t index, int32_t width, int32_t height, const uint8_t *rgba, size_t rgba_len);

/* A value for each parameter, in the order emusen_serenity_chain_parameters gives them, read by the next render. BAD_ARGUMENT unless there is one for each. */
int32_t emusen_serenity_chain_set_parameters(const emusen_serenity_chain *chain, const float *values, size_t count);

/* A parameter's value by its id: 1 with it in `out`, 0 for an id no pass declares. */
int32_t emusen_serenity_chain_value(const emusen_serenity_chain *chain, const uint8_t *id, size_t id_len, float *out);

/* A new frame, RGBA8, each row shown `row_repeat` times. BAD_ARGUMENT for fewer bytes than its size says; DEVICE for a Vulkan call that failed. */
int32_t emusen_serenity_chain_advance(const emusen_serenity_chain *chain, const uint8_t *rgba, size_t rgba_len, int32_t width, int32_t height, int32_t row_repeat);

/*
 * Runs every pass for a viewport and copies the last one's pixels out, RGBA8: four bytes for each pixel of a
 * viewport at least one by one. BAD_ARGUMENT, with nothing run, unless `out` holds them all; DEVICE when no frame
 * has been given yet or a Vulkan call failed.
 */
int64_t emusen_serenity_chain_render(const emusen_serenity_chain *chain, int32_t width, int32_t height, uint8_t *out, size_t cap);

/*
 * The interface's one pointer into the library's memory (EmuSen_RustPlatform.md, section 3.3). The same render,
 * with no copy: `pixels` is the readback itself, valid and not written again until emusen_serenity_lent_release is
 * given `slot`, from any thread, once. A chain lends up to three readbacks at a time; when all are held, `slot` is
 * zero and `pixels` is the chain's own readback, valid only until the chain's next call, for the caller to copy. A
 * chain freed under a lent readback leaves it to its release, and the device with it. `size` is set by the caller
 * to its size of the struct. Releasing a number that names no lent readback is ABSENT.
 */
typedef struct {
    uint32_t size;
    const uint8_t *pixels;
    size_t bytes;
    int32_t width, height, row_bytes;
    uint64_t slot;
} emusen_serenity_lent;

int32_t emusen_serenity_chain_render_lent(const emusen_serenity_chain *chain, int32_t width, int32_t height, emusen_serenity_lent *out);

/*
 * Every pass run for a view of `width` by `height`, no larger than the target, and the last one's picture copied into
 * the target's corner, with no readback and no wait: the
 * submission waits on the device for the target's `free` when `wait_free` is not zero, signals its `ready`, and leaves
 * the image in the transfer-source layout, given to the external queue family. The chain's next call that writes
 * what a pass reads waits for it first. DEVICE when no frame has been given yet or a Vulkan call failed. Since
 * interface 11.
 */
int32_t emusen_serenity_chain_present(const emusen_serenity_chain *chain, const emusen_serenity_shown *shown, int32_t width, int32_t height, int32_t wait_free);

/* The image a draw left its picture in: Vulkan's VkImage and VkImageView as integers, VkFormat and VkImageLayout as
 * numbers, valid until the chain's next call; `size` is set by the caller. Since interface 42. */
typedef struct {
    uint32_t size;
    uint32_t width, height, format, layout, reserved;
    uint64_t image, view;
} emusen_serenity_drawn;

/* Every pass run for a view of `width` by `height`, with no readback, no copy and no wait: the last pass's picture is
 * left in its own image for a host that adopted the device to sample, on the same queue after this submission, which
 * is the whole of the order between them (EmuSen_Qt.md section 1.8). DEVICE when no frame has been given yet or a
 * Vulkan call failed. Since interface 42. */
int32_t emusen_serenity_chain_draw(const emusen_serenity_chain *chain, int32_t width, int32_t height, emusen_serenity_drawn *out);

/* The display's clock as a frame loop keeps it: the swaps a window reported (their count and steady-clock time), the
 * period read from them, smoothed over the swaps between two looks. The host owns the struct, sets `size`, zeroes the
 * rest before the first swap, and leaves it to these calls (EmuSen_Qt.md section 1.8.3). Since interface 44. */
typedef struct {
    uint32_t size, seen;
    uint64_t swaps;
    int64_t at_ns;
    double period_ns;
} emusen_serenity_display_clock;

/* A swap's count and time seen: 0, or a status. Since interface 44. */
int32_t emusen_serenity_pace_saw(emusen_serenity_display_clock *clock, uint64_t swaps, int64_t at_ns);

/* Whether a game whose frames come every `interval_ns` runs one frame a swap, its interval within a hundredth of the
 * display's period: 1, 0, or a status. Since interface 44. */
int32_t emusen_serenity_pace_locks(const emusen_serenity_display_clock *clock, uint64_t interval_ns);

/* The newest picture taken through `lend` as the chain's new frame, read on the device by its next render or present:
 * 1 when there was one newer than the last, 0 when not, a status otherwise. Since interface 11. */
int32_t emusen_serenity_chain_advance_lent(const emusen_serenity_chain *chain, const emusen_serenity_lend *lend);
int32_t emusen_serenity_lent_release(uint64_t slot);

/* A ring (core ABI 1.18's DEVICE_RING): `count` images `width` by `height` and two timeline semaphores, made on the
 * device and exported as opaque file descriptors, which a hosted core's device imports and writes; the descriptors
 * stay the ring's, closed when it is freed. Null when the device cannot make one, with the words why. Freed after the
 * machine it is lent to, and after every chain that advanced from it has rendered. Since interface 28. */
typedef struct emusen_serenity_ring emusen_serenity_ring;

typedef struct {
    uint32_t size, count;
    int64_t ready, done;
    uint8_t device_uuid[16], driver_uuid[16];
} emusen_serenity_ring_info;

/* One image, laid out as emusen_core.h's emusen_ring_image. */
typedef struct {
    uint32_t size, memory_type;
    uint64_t handle, allocation_size;
    uint32_t width, height, format, usage;
} emusen_serenity_ring_image_info;

emusen_serenity_ring *emusen_serenity_ring_new(const emusen_serenity_device *device, uint32_t width, uint32_t height, uint32_t count, emusen_serenity_ring_info *out);
int32_t emusen_serenity_ring_image(const emusen_serenity_ring *ring, uint32_t index, emusen_serenity_ring_image_info *out);
int32_t emusen_serenity_ring_free(emusen_serenity_ring *ring);

/* The picture emusen_core_frame_ring answered, `value` in `slot`, `width` by `height`, as the chain's new frame: its
 * next render or present waits on the device for the ring's `ready` to reach `value`, takes the slot from the external
 * queue family, copies it into the history, gives it back and signals `done` with `value`. Since interface 28. */
int32_t emusen_serenity_chain_advance_ring(const emusen_serenity_chain *chain, const emusen_serenity_ring *ring, uint32_t slot, uint64_t value, int32_t width, int32_t height);

#define EMUSEN_SERENITY_CHAIN_COPIED_IMAGES 0u /* pictures that were copies because every lendable readback was held */
#define EMUSEN_SERENITY_CHAIN_READBACKS 1u     /* readbacks the chain has to lend */
#define EMUSEN_SERENITY_CHAIN_MAX_LENT 2u      /* how many it may have; needs no chain */

int64_t emusen_serenity_chain_get(const emusen_serenity_chain *chain, uint32_t which);

/* The Vulkan format a pass's `#pragma format` names, as the C# resolves the word through its binding's enumeration: `out` is its value, or `fallback` for a word that names none. */
int32_t emusen_serenity_parse_format(const uint8_t *name, size_t name_len, int32_t fallback, int32_t *out);

/* ---- Serenity: the built-in filters and the presets they are written as (EmuSen_Serenity.md, section 3.13), since 35 ---- */

/*
 * The catalog, a JSON document: {"filters": [{"key", "name", "passes" (a filter's fixed passes; none for one made
 * from its values), "built", "consoles" (null for every one), "credit", "settings": [a parameter as the readers give
 * one, with "choices" (null or the names of its values)], "structural", "raw", "defaults" ({console: values}, "" for
 * any console, or null), "aspect" (the double's 64 bits, or null), "crops_itself", "rows_once", "history_depth"}],
 * "screens": [{"console", "kind" ("Television" or "Lcd"), "profile", "hosts_picture", "gap"}], "owed": [{"console",
 * "note"}], "televisions": the consoles drawn on a television row of their own, "crop" (since 45): {"television", the
 * share of the glass a television's raster reached past it, and "most_at_an_edge", the most a crop may hide at one
 * edge, each a double's 64 bits}, a screen of kind "Television" being one with an overscan to crop, "reduce": the
 * reducing pass's GLSL}. A key is a filter's own name, or a simple effect's as
 * "effect.<None|Scanlines|Crt>.<nearest|linear>".
 *
 * Every other call takes a filter as a document: {"key"} for one of the catalog's (an unknown key is BAD_ARGUMENT), or
 * a filter's own description: {"name", "passes", "settings", "defaults", "raw", "rows_once", "history_depth"}, the
 * parts it lacks taken as empty. A pass is {"glsl", "scale" (0 the frame, 1 the rectangle), "linear_source",
 * "history", "width", "height" (each a size or null), "float", "feedback", "name", "linear" (children sampled
 * linearly)}; a size is {"axis": 0 source, 1 viewport, 2 fixed, "factor": bits}. Values cross as {id: bits}; a null
 * `console` is none, and null values are none.
 */
int64_t emusen_serenity_filters(uint8_t *out, size_t cap);
int64_t emusen_serenity_filter_values(const uint8_t *filter, size_t filter_len, const uint8_t *console, size_t console_len, const uint8_t *given, size_t given_len, uint8_t *out, size_t cap);
int64_t emusen_serenity_filter_passes(const uint8_t *filter, size_t filter_len, const uint8_t *values, size_t values_len, uint8_t *out, size_t cap);
int32_t emusen_serenity_filter_reads_raw(const uint8_t *filter, size_t filter_len, const uint8_t *console, size_t console_len, const uint8_t *given, size_t given_len);
int32_t emusen_serenity_filter_reduce_by(const uint8_t *filter, size_t filter_len, int32_t width, int32_t height, int32_t lines);

/* The passes a filter draws with these values, reducing pass first, translated: [{"file", "text", "alias", "width", "height", "float", "linear"}]. PARSE, with the words, for a pass that asks for what no pass provides. */
int64_t emusen_serenity_filter_translate(const uint8_t *filter, size_t filter_len, const uint8_t *values, size_t values_len, int32_t reduce_by, float nudge_x, float nudge_y, uint8_t *out, size_t cap);

/* Writes a filter's preset on a console into a folder of `root` named by its content, once, and gives the preset's path: PARSE as above, IO with the file system's words. */
int64_t emusen_serenity_filter_write(const uint8_t *filter, size_t filter_len, const uint8_t *console, size_t console_len, const uint8_t *chosen, size_t chosen_len, int32_t reduce_by, float nudge_x, float nudge_y, const uint8_t *root, size_t root_len, uint8_t *out, size_t cap);

/* ---- Galaxia: lock-free stack diagnostics, flight recorder and watchdog (since 53) ---- */

/* Initializes the 64 KiB MAP_SHARED diagnostics page, watchdog thread, and SIGUSR1/crash breadcrumb hooks; flags=0 enables defaults. */
int32_t emusen_diag_init(uint32_t flags);

/* Registers the calling thread in a diagnostics slot and returns a positive slot token, or a negative status. */
int64_t emusen_diag_thread_register(const uint8_t *name, size_t name_len, uint32_t role);

/* Updates a registered thread slot's ThreadPhase (0..19) and argument atomically; ABSENT if the token is not active. */
int32_t emusen_diag_thread_phase(uint64_t slot_token, uint32_t phase, uint64_t arg);

/* Releases a registered thread slot and records a thread_exit event; ABSENT if the token is not active. */
int32_t emusen_diag_thread_unregister(uint64_t slot_token);

/* Appends one entry to the wait-free 512-entry seqlock flight recorder ring. */
int32_t emusen_diag_record(uint32_t subsystem, uint32_t level, uint32_t kind, uint64_t a, uint64_t b, const uint8_t *msg, size_t msg_len);

/* Updates active UI screen and window state flags in the shared diagnostics header. */
int32_t emusen_diag_set_ui_state(uint32_t shown_screen, uint32_t prev_screen, uint32_t window_flags);

/* Updates picture feed counters and shader builder phase in the shared diagnostics page. */
int32_t emusen_diag_set_feed_state(uint64_t swaps, uint64_t handed, uint64_t shown, uint64_t dropped, uint64_t repeated, int64_t last_swap_ns, uint64_t drawing_tid, uint32_t builder_phase);

/* Captures the live stack diagnostics snapshot as JSON via the length-query idiom. */
int64_t emusen_diag_snapshot(uint32_t flags, uint8_t *out, size_t len);

/* Atomically writes a JSON diagnostics dump to `path` (or ~/.cache/emusen/diag/latest.json when empty/null) and returns the written path. */
int64_t emusen_diag_dump_file(const uint8_t *path, size_t path_len, uint8_t *out, size_t len);

#ifdef __cplusplus
}
#endif

#endif /* EMUSEN_PLATFORM_H */
