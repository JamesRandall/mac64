import C64Kit
import SwiftUI

/// Which C64 it is, and what's plugged into it.
struct HardwareView: View {
    @State private var s = AppSettings.shared
    @State private var machine = Machine.shared

    var body: some View {
        let _ = s.romsNumber
        let real = !ROMs.shared.fitted(.drive).isEmpty
        Form {
            Section {
                Picker(selection: change($s.ntsc)) { Text("PAL, 50 frames a second").tag(false); Text("NTSC, 60 frames a second").tag(true) } label: { Text("Television"); Text("Europe’s C64s were PAL, and America’s NTSC. Programs written for one can stumble on the other.") }
                Picker(selection: change($s.laterSID)) { Text("6581, the first").tag(false); Text("8580, the C64C’s").tag(true) } label: { Text("SID"); Text("The 6581’s filter growls, and it plays samples louder. The 8580’s cleaner.") }
                LabeledContent { Button("Choose…") { Windows.open(.roms) } } label: { Text("ROMs"); Text("BASIC and KERNAL: \(ROMs.shared.summary(.system))") }
            } header: { Text("Inside") }
            Section {
                Toggle(isOn: change($s.drive8)) { Text("Disc drive 8") }
                Toggle(isOn: change($s.drive9)) { Text("Disc drive 9") }
                Toggle(isOn: change($s.trueDrive)) { Text("Emulate the whole 1541"); Text(real ? "The drive’s own processor runs its own ROM, so fast loaders and protection work." : "It needs a 1541’s ROM of your own. Without one, Mac64 answers for the drives: ordinary loading and saving work, but discs with their own fast loaders may not.") }.disabled(!real)
                Picker(selection: change($s.reu)) { Text("None").tag(0); Text("128K").tag(128); Text("256K").tag(256); Text("512K").tag(512) } label: { Text("Memory expansion"); Text("A RAM Expansion Unit, for the few programs that know one.") }
                Toggle(isOn: change($s.printer)) { Text("Printer"); Text("Device 4, whose paper comes out in the Print Centre: OPEN 4,4 and PRINT#4.") }
                LabeledContent {
                    if machine.cartridge == nil { Button("Plug In…") { machine.insertCartridge() } } else { Button("Pull Out") { machine.ejectCartridge() } }
                } label: { Text("Cartridge"); Text(machine.cartridge?.title ?? "None") }
            } header: { Text("Plugged In") } footer: { Text("Any change here switches the C64 off and on again.").foregroundStyle(.secondary) }
            Section {
                Picker(selection: Binding(get: { s.greenScreen }, set: { s.greenScreen = $0; machine.optionsChanged() })) { Text("Colour").tag(false); Text("Green").tag(true) } label: { Text("Screen") }
                Picker(selection: Binding(get: { s.mouse }, set: { s.mouse = $0; machine.releaseMouse() })) { ForEach(MouseMode.allCases) { Text($0.name).tag($0) } } label: { Text("The Mac’s mouse is"); Text("In port 1. Click the picture to give the C64 the mouse, and ⌃⌘M to take it back.") }
            }
        }
        .formStyle(.grouped).frame(width: 540).fixedSize(horizontal: false, vertical: true)
    }

    private func change<T>(_ b: Binding<T>) -> Binding<T> { Binding(get: { b.wrappedValue }, set: { b.wrappedValue = $0; Machine.shared.hardwareChanged() }) }
}
