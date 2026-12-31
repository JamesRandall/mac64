import Foundation

/// Mac64's Top 25: what to look out in the loft. It's a guide, not a
/// shop: each lights up when your own copy of it is in the library.
struct Classic: Identifiable, Hashable {
    let rank: Int
    let title: String
    let year: Int
    let publisher: String
    let genre: String
    let blurb: String
    let hue: Double
    var id: Int { rank }

    static func matching(title: String) -> Classic? {
        let plain = { (s: String) in s.lowercased().replacingOccurrences(of: #"\((side|disc|disk|tape|part).*"#, with: "", options: .regularExpression).replacingOccurrences(of: "^the ", with: "", options: .regularExpression).filter { $0.isLetter || $0.isNumber || $0 == "+" } }
        let t = plain(title)
        return all.first { plain($0.title) == t }
    }

    static let all: [Classic] = [
        .init(rank: 1, title: "Impossible Mission", year: 1984, publisher: "Epyx", genre: "Platform", blurb: "Dennis Caswell’s somersaulting agent searches Elvin’s furniture for a password. It talks, too, and what it says has never been forgotten.", hue: 0.6),
        .init(rank: 2, title: "Paradroid", year: 1985, publisher: "Hewson", genre: "Shoot ’em up", blurb: "Andrew Braybrook’s fleet of ships full of robots gone wrong. Shoot them, or take them over in a duel of logic gates.", hue: 0.1),
        .init(rank: 3, title: "The Last Ninja", year: 1987, publisher: "System 3", genre: "Arcade adventure", blurb: "Six islands of painted landscape, fighting and awkward stepping stones, to one of the great SID soundtracks.", hue: 0.36),
        .init(rank: 4, title: "Turrican II", year: 1991, publisher: "Rainbow Arts", genre: "Run and gun", blurb: "Manfred Trenz showing off: huge levels, dozens of enemies, and a machine from 1982 not even out of breath.", hue: 0.08),
        .init(rank: 5, title: "Maniac Mansion", year: 1987, publisher: "Lucasfilm Games", genre: "Adventure", blurb: "The house, the tentacles and the hamster. It gave its name to SCUMM, and pointed and clicked before nearly everybody.", hue: 0.76),
        .init(rank: 6, title: "Pirates!", year: 1987, publisher: "MicroProse", genre: "Strategy", blurb: "Sid Meier’s Caribbean: trade, plunder, duel, dance with governors’ daughters, and know when to retire.", hue: 0.55),
        .init(rank: 7, title: "Elite", year: 1985, publisher: "Firebird", genre: "Space trading", blurb: "Eight galaxies to make a dishonest living in. This one plays The Blue Danube while the docking computer does the hard part.", hue: 0.33),
        .init(rank: 8, title: "Boulder Dash", year: 1984, publisher: "First Star", genre: "Puzzle", blurb: "Dig, grab the diamonds, and don’t stand under anything. Rockford taps his foot if you take too long.", hue: 0.07),
        .init(rank: 9, title: "Wizball", year: 1987, publisher: "Sensible Software", genre: "Shoot ’em up", blurb: "A bouncing wizard, his cat, and a world with its colours stolen. Martin Galway’s music is as strange and lovely as the rest.", hue: 0.88),
        .init(rank: 10, title: "Summer Games II", year: 1985, publisher: "Epyx", genre: "Sport", blurb: "Eight more events and eight people round one computer. The rowing and the triple jump have ended many friendships and joysticks.", hue: 0.15),
        .init(rank: 11, title: "Bruce Lee", year: 1984, publisher: "Datasoft", genre: "Platform", blurb: "Lanterns, a ninja and the Green Yamo, whom a second player can be. Small, quick and perfectly formed.", hue: 0.02),
        .init(rank: 12, title: "Archon", year: 1983, publisher: "Electronic Arts", genre: "Strategy", blurb: "Chess, if the pieces fought for the square when they got there.", hue: 0.7),
        .init(rank: 13, title: "Uridium", year: 1986, publisher: "Hewson", genre: "Shoot ’em up", blurb: "Braybrook again. Skim along the hulls of Super-Dreadnoughts at fifty frames a second, trying not to meet the masts.", hue: 0.58),
        .init(rank: 14, title: "M.U.L.E.", year: 1983, publisher: "Electronic Arts", genre: "Strategy", blurb: "Four settlers, one planet and a stubborn mule. Dani Bunten’s economics lesson is still one of the best games there is for four.", hue: 0.24),
        .init(rank: 15, title: "International Karate+", year: 1987, publisher: "System 3", genre: "Fighting", blurb: "Archer Maclean put a third fighter on the beach. There’s a key that drops everybody’s trousers.", hue: 0.04),
        .init(rank: 16, title: "Creatures", year: 1990, publisher: "Thalamus", genre: "Platform", blurb: "Clyde Radcliffe is adorable, and what happens to his friends in the torture chambers isn’t.", hue: 0.3),
        .init(rank: 17, title: "The Sentinel", year: 1986, publisher: "Firebird", genre: "Puzzle", blurb: "Geoff Crammond’s ten thousand landscapes, and something at the top of each that turns, slowly, to look at you.", hue: 0.48),
        .init(rank: 18, title: "Armalyte", year: 1988, publisher: "Thalamus", genre: "Shoot ’em up", blurb: "Bosses as big as the screen, a drone that does as it’s told, and more sprites than anyone thought there could be.", hue: 0.64),
        .init(rank: 19, title: "Ghosts ’n Goblins", year: 1986, publisher: "Elite", genre: "Platform", blurb: "Arthur in his underpants. Remembered at least as fondly for Mark Cooksey’s music as for being fair.", hue: 0.82),
        .init(rank: 20, title: "Mayhem in Monsterland", year: 1993, publisher: "Apex", genre: "Platform", blurb: "At the very end, the Rowlands brothers found the C64 had another trick left. Scrolling and colour from a much later machine.", hue: 0.93),
        .init(rank: 21, title: "Lode Runner", year: 1983, publisher: "Brøderbund", genre: "Platform", blurb: "Dig a hole, wait for a guard to fall in, and run over their head. Then make your own levels.", hue: 0.17),
        .init(rank: 22, title: "Raid on Bungeling Bay", year: 1984, publisher: "Brøderbund", genre: "Shoot ’em up", blurb: "Will Wright’s first game. He liked building the islands more than bombing them, and went on to make SimCity.", hue: 0.52),
        .init(rank: 23, title: "Delta", year: 1987, publisher: "Thalamus", genre: "Shoot ’em up", blurb: "A severe sideways shooter with a Rob Hubbard score that you mix yourself while the tape loads.", hue: 0.67),
        .init(rank: 24, title: "Bubble Bobble", year: 1987, publisher: "Firebird", genre: "Platform", blurb: "Two small dragons, a hundred screens, and a tune that will be with you for life. Bring somebody.", hue: 0.4),
        .init(rank: 25, title: "Jumpman", year: 1983, publisher: "Epyx", genre: "Platform", blurb: "Randy Glover’s thirty levels, every one with an idea of its own. Pick your speed, then regret it.", hue: 0.95),
    ]
}
