import C64Kit
import CGtk
import Foundation

/// Which C64 it is, and what's plugged into it.
@MainActor
enum HardwareWindow {
    private static var s: AppSettings { .shared }
    private static var m: Machine { .shared }

    static func make() -> Window { toolWindow("Hardware", 600, 780, page()) }

    /// (It's a page of Preferences too.)
    static func page() -> Widget {
        let changed = { m.hardwareChanged() }
        let roms = ActionRow("ROMs").suffix(Button("Choose…") { Windows.open(.roms) }.align(vertical: GTK_ALIGN_CENTER))
        roms.track { _ = (s.romsNumber, s.roms); roms.subtitle = "BASIC and KERNAL: \(ROMs.shared.summary(.system))" }
        let real = SettingsWindow.toggle("Emulate the whole 1541", " ", \.trueDrive, changed)
        real.track {
            _ = (s.romsNumber, s.roms)
            let has = !ROMs.shared.fitted(.drive).isEmpty
            real.isEnabled = has
            real.subtitle = has ? "The drive’s own processor runs its own ROM, so fast loaders and protection work." : "It needs a 1541’s ROM of your own. Without one, \(App.name) answers for the drives: ordinary loading and saving work, but discs with their own fast loaders may not."
        }
        let plug = Button("Plug In…") { if m.cartridge == nil { m.insertCartridge() } else { m.ejectCartridge() } }.align(vertical: GTK_ALIGN_CENTER), cartridge = ActionRow("Cartridge").suffix(plug)
        cartridge.track { plug.label = m.cartridge == nil ? "Plug In…" : "Pull Out"; cartridge.subtitle = m.cartridge?.title ?? "None" }
        return PreferencesPage {
            PreferencesGroup(title: "Inside") {
                SettingsWindow.pick("Television", "Europe’s C64s were PAL, and America’s NTSC. Programs written for one can stumble on the other.", [(false, "PAL, 50 frames a second"), (true, "NTSC, 60 frames a second")], \.ntsc, changed)
                SettingsWindow.pick("SID", "The 6581’s filter growls, and it plays samples louder. The 8580’s cleaner.", [(false, "6581, the first"), (true, "8580, the C64C’s")], \.laterSID, changed)
                roms
            }
            PreferencesGroup(title: "Plugged In", description: "Any change here switches the C64 off and on again.") {
                SettingsWindow.toggle("Disc drive 8", nil, \.drive8, changed)
                SettingsWindow.toggle("Disc drive 9", nil, \.drive9, changed)
                real
                SettingsWindow.pick("Memory expansion", "A RAM Expansion Unit, for the few programs that know one.", [(0, "None"), (128, "128K"), (256, "256K"), (512, "512K")], \.reu, changed)
                SettingsWindow.toggle("Printer", "Device 4, whose paper comes out in the Print Centre: OPEN 4,4 and PRINT#4.", \.printer, changed)
                cartridge
            }
            PreferencesGroup {
                SettingsWindow.pick("Screen", nil, [(false, "Colour"), (true, "Green")], \.greenScreen) { m.optionsChanged() }
                SettingsWindow.mouse("In port 1. Click the picture to give the C64 the mouse, and Alt+Ctrl+M to take it back.")
            }
        }
    }
}
