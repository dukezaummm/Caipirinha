// Indio Six Menu - character attributes: Jason's and Lucia's four attribute ranks (health/strength, cardio, melee stamina,
// focus), 0 to 100, the levels the phone's fitness app shows.
//
// The natives and ids come from oakboat/gta6master (MIT, src/player_progress.cpp, analysis/ps5-feature-port.md) and were
// checked in game on larp 1.3.0, game 1.0.2.1 (2026-12-11): reading the "rank" and "points" stats gave the values the
// app showed, and after the set both read 100 and the app's Cardio showed level 4/4.
//   0xC9441974E6FA0BD7(character, attribute, rank)  the attribute's rank (also set at attribute + 30, as oakboat does)
//   STAT_ID_SET_INT 0x6A19A1115B220A20(&id, value) / STAT_ID_GET_INT 0x37FD10C1898043D5(&id, &out)
//   id = {kind, item, scope, -1}: kind joaat("rank") 0xE118B47E or joaat("points") 0x87F41B44,
//   item the attribute's, scope the character's.
#include "kerosene.h"

namespace attributes {
namespace {
constexpr uint64_t kRankSet = 0xC9441974E6FA0BD7ull, kStatSet = 0x6A19A1115B220A20ull, kStatGet = 0x37FD10C1898043D5ull;
constexpr uint32_t kCharacters[2] = {0x2FE5AF54u, 0x257E5BACu};  // joaat("lucia"), joaat("jason")
constexpr uint32_t kScopes[2] = {0xB3634B85u, 0x25350E5Cu};
constexpr uint32_t kItems[4] = {0x9DCAFF51u, 0xBCE54899u, 0x5370CE85u, 0x3FCF821Au};
constexpr uint32_t kKinds[2] = {0xE118B47Eu, 0x87F41B44u};  // rank, points
const char* const kNames[4] = {"Health (Strength)", "Cardio (Stamina)", "Melee Stamina", "Focus"};
const char* const kNewNames[4] = {"New Health (Strength)", "New Cardio (Stamina)", "New Melee Stamina", "New Focus"};

struct StatId {
    uint32_t kind, item, scope;
    int32_t index;
};

int g_who = 0;                          // 0 Lucia, 1 Jason, 2 both
int g_target[4] = {100, 100, 100, 100};  // what Apply sets

bool supported() {
    static const bool ok = game::nativeOk(kRankSet) && game::nativeOk(kStatSet) && game::nativeOk(kStatGet);
    return ok;
}

int read(int who, int attr) {
    StatId id{kKinds[0], kItems[attr], kScopes[who], -1};
    int32_t out[2] = {-1, 0};
    nativeInit(kStatGet);
    nativePush64(reinterpret_cast<uint64_t>(&id));
    nativePush64(reinterpret_cast<uint64_t>(&out[0]));
    const uint64_t* r = nativeCall();
    return r && (r[0] & 0xFF) ? out[0] : -1;
}

bool write(int who, int attr, int value) {
    value = value < 0 ? 0 : value > 100 ? 100 : value;
    for (int extra : {0, 30}) {
        nativeInit(kRankSet);
        nativePush64(kCharacters[who]);
        nativePush64(uint64_t(attr + extra));
        nativePush64(uint64_t(value));
        nativeCall();
    }
    bool ok = true;
    for (uint32_t kind : kKinds) {
        StatId id{kind, kItems[attr], kScopes[who], -1};
        nativeInit(kStatSet);
        nativePush64(reinterpret_cast<uint64_t>(&id));
        nativePush64(uint64_t(uint32_t(value)));
        const uint64_t* r = nativeCall();
        ok = ok && r && (r[0] & 0xFF);
    }
    return ok;
}

// Applies values[] to the chosen character(s); reads back and says how it went.
void apply(const int* values) {
    if (!supported()) return util::notify("Attributes aren't available on this game build");
    int done = 0, failed = 0;
    for (int who = 0; who < 2; ++who) {
        if (g_who != 2 && g_who != who) continue;
        for (int a = 0; a < 4; ++a) {
            if (write(who, a, values[a]) && read(who, a) == (values[a] < 0 ? 0 : values[a] > 100 ? 100 : values[a])) ++done;
            else ++failed;
        }
    }
    util::log("attributes: %d set, %d not confirmed (who %d)", done, failed, g_who);
    if (failed) util::notify("Attributes: %d set, %d not confirmed by the game", done, failed);
    else util::notify("Attributes applied. Save the game to keep them");
}

std::string valueText(int attr) {
    static double s_next[4] = {};
    static std::string s_text[4];
    const double t = util::now();
    if (t < s_next[attr]) return s_text[attr];
    s_next[attr] = t + 1.0;
    if (!supported()) return s_text[attr] = "";
    if (g_who == 2) {
        const int l = read(0, attr), j = read(1, attr);
        return s_text[attr] = l < 0 || j < 0 ? std::string() : util::fmt("Lucia %d / Jason %d", l, j);
    }
    const int v = read(g_who, attr);
    return s_text[attr] = v < 0 ? std::string() : util::fmt("%d / 100", v);
}
}  // namespace

int buildMenu() {
    const int id = ui::create("Attributes", "attributes");
    ui::get(id).list("Character", &g_who, {"Lucia", "Jason", "Both"}, "Whose attributes the rows below show and change.");
    for (int a = 0; a < 4; ++a)
        ui::get(id).info(kNames[a], "The attribute's level now, from 0 to 100, as the game keeps it (the phone's fitness app shows it as "
                         "its level bars: 100 is the full level).", [a] { return valueText(a); });
    ui::get(id)
        .action("Max All Attributes", "Puts the four attributes of the chosen character at 100, the highest level. Save the game "
                "afterwards so it stays.", [] {
            const int full[4] = {100, 100, 100, 100};
            apply(full);
        });
    for (int a = 0; a < 4; ++a)
        ui::get(id).integer(kNewNames[a], &g_target[a], 0, 100, 5, "%d", "The value Apply Values sets this attribute to.");
    ui::get(id).action("Apply Values", "Sets the four attributes of the chosen character to the values above.", [] { apply(g_target); });
    if (!supported()) ui::get(id).na();
    return id;
}
}  // namespace attributes
