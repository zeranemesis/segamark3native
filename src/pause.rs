//! What the player can do and change, as lines of the menu: over a game with F1, and in the launcher.
use crate::{cheats::{self, Cheat}, filter::{forces, names}, lang::{self, tr, trf}, menu::{Act, Clock, Info, Is, Keys, Menu, Page, Prize, Row, Shot}, ra::Book,
    ui::{ahead, boost, glasses, own_key, place, rate, Config, Input, Pictures, Slots, DEAD, FAST, JOBS, N, PAD, USUAL}};

/// A setting.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Set { Full, Volume, Filter, Mist, Sync, All, Crop, Glasses, Fm, Boost, Rate, Place, Ahead, Fast, Dead, Force, Exact, Rest, Resume, Covers, Language, Reset, Own }
impl Set {
    fn name(self) -> &'static str {
        match self {
            Set::Full => tr("Plein écran", "Full screen"), Set::Volume => "Volume", Set::Filter => tr("Filtre", "Filter"), Set::Mist => tr("Fondre les trames", "Melt dithering"), Set::Sync => tr("Image calée sur l'écran", "Sync to the screen"),
            Set::All => tr("Sprites sans clignoter", "No sprite flicker"), Set::Crop => tr("Cacher le bord gauche", "Hide the left edge"), Set::Glasses => tr("Jeux 3-D", "3-D games"), Set::Fm => tr("Son FM (Japon)", "FM sound (Japan)"), Set::Boost => tr("Processeur", "Processor"),
            Set::Rate => tr("Images par seconde", "Frames per second"), Set::Place => "Console", Set::Ahead => tr("Réponse des boutons", "Button response"), Set::Fast => tr("Avance rapide", "Fast forward"), Set::Dead => tr("Zone morte du stick", "Stick dead zone"),
            Set::Force => tr("Force du lissage", "Smoothing strength"), Set::Exact => tr("Pixels tous identiques", "Equal pixels"), Set::Rest => tr("Pause hors fenêtre", "Pause in background"), Set::Resume => tr("Reprendre où j'ai quitté", "Resume where I left"),
            Set::Covers => tr("Jaquettes (Internet)", "Covers (Internet)"), Set::Language => "Langue / Language", Set::Reset => tr("Réglages d'origine", "Default settings"), Set::Own => tr("Réglages à part pour ce jeu", "Own settings for this game"),
        }
    }
    /// What it does.
    fn about(self, c: &Config) -> &'static str {
        match self {
            Set::Full => tr("Un jeu s'ouvre toujours en plein écran. F11 change aussi.", "A game always opens in full screen. F11 changes it too."),
            Set::Volume => tr("Son du jeu et des menus.", "Sound of the game and of the menus."),
            // The menu is mixed by the processor, which has only the flat television.
            Set::Filter if c.filter == crate::filter::CURVED => tr("L'aspect de l'image. L'arrondi et le halo se voient en revenant au jeu.", "How the picture looks. The curve and the glow show once back in the game."),
            Set::Filter => tr("L'aspect de l'image. Le jeu à droite montre le résultat.", "How the picture looks. The game on the right shows the result."),
            Set::Mist => tr("Les damiers de points deviennent de vraies transparences.", "Checkered dots become true transparency."),
            Set::Sync => tr("Défilements réguliers, si la fréquence de l'écran convient au jeu.", "Even scrolling, when the rate of the screen suits the game."),
            Set::All => tr("Montre tous les personnages, même à plus de 8 par ligne.", "Shows every character, even beyond 8 on a line."),
            Set::Crop => tr("Cache la colonne qui scintille à gauche dans certains jeux.", "Hides the column that flickers on the left in some games."),
            Set::Glasses => tr("Comment montrer les jeux prévus pour les lunettes 3-D.", "How to show the games made for the 3-D glasses."),
            Set::Fm => tr("La musique des consoles japonaises, si le jeu en a une.", "The music of Japanese consoles, if the game has it."),
            Set::Boost => tr("Contre les ralentissements. Quelques jeux peuvent mal le supporter.", "Against slowdowns. A few games may not like it."),
            Set::Rate => tr("60 est plus rapide que 50.", "60 is faster than 50."),
            Set::Place => tr("Certains jeux changent selon le pays.", "Some games change with the country."),
            Set::Ahead => tr("Montre plus tôt l'effet des boutons. Demande un PC plus rapide.", "Shows the effect of the buttons earlier. Needs a faster PC."),
            Set::Fast => tr("Vitesse quand on tient Tab ou la gâchette droite.", "Speed while Tab or the right trigger is held."),
            Set::Dead => tr("Augmentez si le personnage avance tout seul.", "Raise it if the character moves by itself."),
            Set::Force => tr("Ne sert qu'avec le filtre lissé. Moins fort, les petites lettres restent plus lisibles.", "Only for the smooth filter. When lighter, small letters stay easier to read."),
            Set::Exact => tr("Chaque pixel du jeu a la même taille. L'image peut être plus petite.", "Every pixel of the game has the same size. The picture may be smaller."),
            Set::Rest => tr("Le jeu s'arrête quand vous passez à une autre fenêtre.", "The game stops when you go to another window."),
            Set::Resume => tr("Garde la partie quand vous quittez, et propose de la reprendre.", "Keeps the game when you leave, and offers to continue it."),
            Set::Covers => tr("Cherche les jaquettes sur Internet d'après le nom du jeu.", "Looks for covers on the Internet by the name of the game."),
            Set::Language => tr("Langue des menus.", "Language of the menus."),
            Set::Reset => tr("Remet tout comme au départ, sauf les touches, le dossier et le compte.", "Puts everything back, except the keys, the folder and the account."),
            Set::Own => tr("Les réglages d'image, de console et de commandes ne valent plus que pour ce jeu.", "The picture, console and control settings are for this game only."),
        }
    }
    fn switch(self, c: &mut Config) -> Option<&mut bool> { Some(match self { Set::Full => &mut c.full, Set::Mist => &mut c.mist, Set::Sync => &mut c.sync, Set::All => &mut c.all, Set::Crop => &mut c.crop, Set::Fm => &mut c.fm, Set::Covers => &mut c.covers, Set::Exact => &mut c.exact, Set::Rest => &mut c.rest, Set::Resume => &mut c.resume, _ => return None }) }
    /// Where a choice is kept, and what it can be.
    fn choice(self, c: &mut Config) -> Option<(&mut u8, Vec<String>)> {
        let words = |l: &[&str]| l.iter().map(|w| w.to_string()).collect();
        Some(match self {
            Set::Filter => (&mut c.filter, words(&names())), Set::Force => (&mut c.force, words(&forces().map(|f| f.0))), Set::Glasses => (&mut c.glasses, words(&glasses())), Set::Boost => (&mut c.boost, words(&boost().map(|b| b.0))), Set::Rate => (&mut c.rate, words(&rate())), Set::Place => (&mut c.place, words(&place())),
            Set::Ahead => (&mut c.ahead, words(&ahead())), Set::Fast => (&mut c.fast, FAST.map(|n| format!("×{n}")).into()), Set::Dead => (&mut c.dead, DEAD.map(|n| format!("{n} %")).into()), _ => return None,
        })
    }
    fn is(self, c: &Config) -> Is {
        if let (Set::Own, Some(on)) = (self, c.own) { return Is::Switch(on); }
        let (mut c, mut usual) = (c.clone(), Config::default());
        if let Some(&mut on) = self.switch(&mut c) { return Is::Switch(on); }
        if let (Some((&mut at, words)), Some((&mut first, _))) = (self.choice(&mut c), self.choice(&mut usual)) { return Is::Choice(words[at as usize].clone(), at != first); }
        match self { Set::Volume => Is::Level(c.volume), Set::Language => Is::Choice(tr("Français", "English").into(), false), _ => Is::Button(String::new()) }
    }
    fn change(self, c: &mut Config, back: bool) {
        if let Some(on) = self.switch(c) { *on = !*on; }
        else if let Some((at, words)) = self.choice(c) { let n = words.len(); *at = ((*at as usize + if back { n - 1 } else { 1 }) % n) as u8; }
        else if self == Set::Own { c.part(); }
        else if self == Set::Language { c.english = !c.english; lang::set(c.english); }
        // The keys stay: they have their own line for that.
        else if self == Set::Reset { let (d, keys, pad, dead) = (Config::default(), c.keys, c.pad, c.dead); c.take(&d.game()); (c.volume, c.fast, c.sync, c.rest, c.resume, c.keys, c.pad, c.dead) = (d.volume, d.fast, d.sync, d.rest, d.resume, keys, pad, dead); }
    }
}

/// What a line of the menu does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Line { Words, Set(Set), Looks, /** Of the keyboard; by its number for the first player. */ Button(usize), /** What a button of a pad does. */ Job(usize), Keys, Folder, Cheat(usize), Code, Name, Add, User, Pass, Connect, Leave }
/// Filters of the three pictures.
const LOOKS: [u8; 3] = [0, 1, 2];
/// The other keys, on the keyboard and on the pad.
fn help() -> [[&'static str; 3]; 11] {
    [["Menu", tr("F1 ou Échap", "F1 or Esc"), "Select + Start"], [tr("Plein écran", "Full screen"), "F11", ""], [tr("Sauver l'état", "Save state"), "F5", ""], [tr("Charger l'état", "Load state"), "F7", ""], [tr("Changer de place", "Next slot"), "F6", ""],
    [tr("Avance rapide", "Fast forward"), tr("Tenir Tab", "Hold Tab"), tr("Gâchette droite", "Right trigger")], [tr("Revenir en arrière", "Rewind"), tr("Tenir Retour", "Hold Backspace"), tr("Gâchette gauche", "Left trigger")], [tr("Ralenti", "Slow motion"), "F8", ""], [tr("Image par image", "Frame by frame"), "F9", ""], [tr("Photo de l'écran", "Screenshot"), "F12", ""], [tr("Pistolet, molette, boule", "Gun, paddle, ball"), tr("Souris", "Mouse"), ""]]
}

/// The menu and what is being typed in it.
pub struct Board {
    menu: Menu,
    /// The key of this line is about to be pressed, for a player.
    waiting: Option<(Line, usize)>,
    /// Name and password of the account; a code and its name.
    user: String, pass: String, code: String, name: String, wrong: bool,
}
/// What the launcher has to do.
#[derive(PartialEq, Debug)]
pub enum Wish { Nothing, Close, Folder }
impl Board {
    fn new(pages: &[Page], game: bool, c: &Config, pad: bool) -> Board { Board { menu: Menu::new(pages, game, pad), waiting: None, user: c.user.clone(), pass: String::new(), code: String::new(), name: String::new(), wrong: false } }
    /// The settings of the launcher.
    pub fn launcher(c: &Config, pad: bool) -> Board { Board::new(&[Page::Resume, Page::General, Page::Picture, Page::Smooth, Page::Sound, Page::Controls, Page::Success], false, c, pad) }

    /// The lines of the page.
    fn lines(&self, c: &Config, l: &[Cheat]) -> Vec<(Line, Row)> {
        let set = |s: Set| (Line::Set(s), Row::new(s.name(), s.is(c), s.about(c)));
        let title = |t: &str| (Line::Words, Row::new(t, Is::Title, ""));
        let texts = |l: &[&str]| l.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        use Set::*;
        match self.menu.page() {
            Page::Picture => {
                let cards = [[tr("Pixels nets", "Sharp pixels"), tr("Comme les données", "As the data"), tr("du jeu", "of the game")], [tr("Lissé", "Smooth"), tr("Contours arrondis", "Rounded edges"), "xBR"], [tr("Télé", "Television"), tr("Lignes et halo", "Lines and glow"), tr("d'un tube", "of a tube")]];
                let mut l = vec![(Line::Looks, Row::new("", Is::Cards(cards.map(|c| c.map(String::from)), LOOKS.iter().position(|&f| f == c.filter)), Filter.about(c)))];
                l.extend([Filter, Force, Mist, Full, Exact, All, Crop, Glasses].map(set));
                if c.own.is_some() { l.extend([Own, Reset, Language].map(set)); }
                l
            }
            Page::Smooth => [Sync, Ahead, Boost, Fast, Rest, Resume].map(set).into_iter().chain([Rate, Place].map(|s| (Line::Set(s), Row::new(s.name(), s.is(c), s.about(c)).later()))).collect(),
            Page::Sound => vec![set(Volume), (Line::Set(Fm), Row::new(Fm.name(), Fm.is(c), Fm.about(c)).later())],
            Page::Controls => {
                let press = |line: Line, who: usize, name: String| if self.waiting == Some((line, who)) { tr("Appuyez…", "Press…").into() } else { name };
                let heads = |a: &str, b: &str| (Line::Words, Row::new("", Is::Heads(texts(&[a, b])), ""));
                let mut l = vec![heads(tr("Clavier, joueur 1", "Keyboard, player 1"), tr("Clavier, joueur 2", "Keyboard, player 2"))];
                l.extend([tr("Haut", "Up"), tr("Bas", "Down"), tr("Gauche", "Left"), tr("Droite", "Right"), tr("Bouton 1", "Button 1"), tr("Bouton 2", "Button 2"), "Pause"].into_iter().enumerate().map(|(k, name)| {
                    // The console has a single pause.
                    let (line, b) = (Line::Button(k), if k == 6 { N - 1 } else { k });
                    let cells = [0, 1].iter().take(if k == 6 { 1 } else { 2 }).map(|&who| press(line, who, own_key(c, b + 6 * who))).collect();
                    (line, Row::new(name, Is::Cells(cells), tr("Entrée, puis la touche voulue. Échap annule, Retour arrière remet celle d'origine.", "Enter, then the key you want. Esc cancels, Backspace puts back the usual one.")))
                }));
                l.push(heads(tr("Manette 1", "Pad 1"), tr("Manette 2", "Pad 2")));
                l.extend([tr("Bouton 1", "Button 1"), tr("Bouton 2", "Button 2"), "Pause", tr("Bouton 1 répété", "Button 1 auto"), tr("Bouton 2 répété", "Button 2 auto")].into_iter().enumerate().map(|(k, name)| {
                    let cells = [0, 1].map(|who| press(Line::Job(k), who, match c.pad[who][k] { 0 => USUAL[k], b => PAD[b as usize - 1] }.into()));
                    (Line::Job(k), Row::new(name, Is::Cells(cells.into()), tr("Entrée, puis le bouton voulu. Échap annule, Retour arrière remet celui d'origine. Répété : tir automatique tant que le bouton est tenu.", "Enter, then the button you want. Esc cancels, Backspace puts back the usual one. Auto: fires again and again while it is held.")))
                }));
                l.push(set(Dead));
                l.push((Line::Keys, Row::new(tr("Remettre les touches d'origine", "Default keys"), Is::Button(String::new()), tr("Celles du clavier et des manettes, pour les deux joueurs.", "Those of the keyboard and of the pads, for both players."))));
                l.push(title(tr("Pendant le jeu", "During the game")));
                l.push(heads(tr("Clavier, souris", "Keyboard, mouse"), tr("Manette", "Pad")));
                l.extend(help().map(|[name, key, pad]| (Line::Words, Row::new(name, Is::Show(texts(&[key, pad])), ""))));
                l
            }
            Page::Codes => {
                let mut rows: Vec<_> = l.iter().enumerate().map(|(k, c)| {
                    let is = if cheats::decode(&c.code).is_none() { Is::Choice(tr("Illisible", "Unreadable").into(), true) } else { Is::Switch(c.on) };
                    (Line::Cheat(k), Row::new(if c.name.is_empty() { &c.code } else { &c.name }, is, trf!("Code : {}", "Code: {}", c.code)))
                }).collect();
                let shapes = tr("Game Genie : 123-456, 123-456-789. Action Replay : 00C0-A103. Adresse et valeur : C0A1:03. Plusieurs ensemble : 123-456+789-ABC.", "Game Genie: 123-456, 123-456-789. Action Replay: 00C0-A103. Address and value: C0A1:03. Several together: 123-456+789-ABC.");
                rows.push(title(if self.wrong { tr("Ce code n'est pas valable", "This code is not valid") } else { tr("Nouveau code", "New code") }));
                rows.push((Line::Code, Row::new("Code", Is::Field(self.code.clone()), shapes)));
                rows.push((Line::Name, Row::new(tr("Nom", "Name"), Is::Field(self.name.clone()), tr("Ce que fait le code, pour vous y retrouver.", "What the code does, to find it again."))));
                rows.push((Line::Add, Row::new(tr("Ajouter ce code", "Add this code"), Is::Button(String::new()), tr("Il sert tout de suite, et reste d'une partie à l'autre.", "It works at once, and stays from one game to the next."))));
                rows
            }
            Page::Success => {
                let about = tr("Les succès de RetroAchievements se gagnent en mode normal (softcore). Le mot de passe n'est pas conservé.", "The achievements of RetroAchievements are won in softcore mode. The password is not kept.");
                let mut l = if c.token.is_empty() { vec![title(tr("Votre compte RetroAchievements", "Your RetroAchievements account")), (Line::User, Row::new(tr("Nom", "Name"), Is::Field(self.user.clone()), about)), (Line::Pass, Row::new(tr("Mot de passe", "Password"), Is::Field("•".repeat(self.pass.chars().count())), about)), (Line::Connect, Row::new(tr("Se connecter", "Log in"), Is::Button(String::new()), about))] }
                    else { vec![(Line::Leave, Row::new(tr("Se déconnecter", "Log out"), Is::Button(c.user.clone()), about))] };
                if !c.said.is_empty() { l.push(title(&c.said)); }
                l
            }
            Page::General => {
                let mut l = vec![(Line::Folder, Row::new(tr("Dossier des jeux", "Games folder"), Is::Button(c.dir.file_name().unwrap_or(c.dir.as_os_str()).to_string_lossy().into()), c.dir.to_string_lossy()))];
                l.extend([Language, Covers, Reset].map(set));
                l
            }
            _ => vec![],
        }
    }
    /// True if the key or the button that was waited for came, or anything else was done with it.
    fn wait(&mut self, i: &Input, c: &mut Config) -> bool {
        let Some((line, who)) = self.waiting else { return false };
        match (i.key, i.pad, line) {
            (Some(0x1B), ..) => self.waiting = None,
            // F1 stays the key of the menu.
            (Some(k), _, Line::Button(b)) if k != 0x70 => { c.keys[key(b, who)] = k; self.waiting = None; }
            (_, Some(b), Line::Job(k)) => { c.pad[who][k] = b + 1; self.waiting = None; }
            _ => {}
        }
        true
    }
    /// Does what the menu asks for, unless it is not for the settings; true if the launcher has to look for games.
    fn apply(&mut self, act: Act, what: &[Line], c: &mut Config, l: &mut Vec<Cheat>) -> bool {
        let line = |k: usize| what.get(k).copied().unwrap_or(Line::Words);
        match act {
            Act::Change(k, back) => match line(k) {
                Line::Set(s) => s.change(c, back),
                Line::Keys => (c.keys, c.pad, c.dead) = ([0; N], [[0; JOBS]; 2], 2),
                Line::Cheat(k) => l[k].on ^= true,
                Line::Add => {
                    self.wrong = cheats::decode(&self.code).is_none();
                    if !self.wrong { l.push(Cheat { code: std::mem::take(&mut self.code).to_uppercase(), name: std::mem::take(&mut self.name).trim().into(), on: true }); }
                }
                Line::Connect => c.said = if self.user.trim().is_empty() || self.pass.is_empty() { tr("Nom et mot de passe, s'il vous plaît", "Name and password, please") } else { c.ask = Some((self.user.trim().into(), std::mem::take(&mut self.pass))); tr("Connexion…", "Connecting…") }.into(),
                Line::Leave => { c.token.clear(); c.said.clear(); }
                Line::Folder => return true,
                _ => {}
            },
            Act::Pick(_, k) => c.filter = LOOKS[k],
            Act::Level(_, v) => c.volume = v,
            Act::Cell(k, who) => self.waiting = Some((line(k), who)),
            Act::Type(k, text, erase) => {
                let (field, most) = match line(k) { Line::Code => (&mut self.code, 400), Line::Name => (&mut self.name, 40), Line::User => (&mut self.user, 64), Line::Pass => (&mut self.pass, 64), _ => return false };
                if erase { field.pop(); }
                let room = most - field.chars().count().min(most);
                field.extend(text.chars().filter(|c| most != 400 || !c.is_whitespace()).take(room));
            }
            Act::Delete(k, who) => match line(k) { Line::Cheat(k) => { l.remove(k); } Line::Button(b) => c.keys[key(b, who)] = 0, Line::Job(k) => c.pad[who][k] = 0, _ => {} },
            _ => {}
        }
        false
    }
    /// One picture of the settings of the launcher.
    pub fn update(&mut self, i: &Input, c: &mut Config) -> Wish {
        let waited = self.wait(i, c);
        if i.toggle && !waited { return Wish::Close; }
        let (what, rows): (Vec<_>, _) = self.lines(c, &[]).into_iter().unzip();
        let act = self.menu.update(&keys(i, waited), &Info { rows, ..Info::default() });
        if act == Act::Close { Wish::Close } else if self.apply(act, &what, c, &mut vec![]) { Wish::Folder } else { Wish::Nothing }
    }
    pub fn moves(&self) -> bool { self.waiting.is_some() || self.menu.moves() }
    pub fn draw(&self, dots: &mut [u32], wide: usize, c: &Config) {
        let rows = self.lines(c, &[]).into_iter().map(|l| l.1).collect();
        self.menu.draw(dots, wide, &Info { title: "Segamark3native", rows, ..Info::default() });
    }
}
/// Number of a button of the keyboard in the settings.
fn key(line: usize, who: usize) -> usize { if line == 6 { N - 1 } else { line + 6 * who } }
/// For the menu. `waited`: they were for a button to choose.
fn keys(i: &Input, waited: bool) -> Keys {
    if waited { return Keys { key: i.key.is_some(), pad: i.pad.is_some(), ..Keys::default() }; }
    let delete = i.key == Some(0x2E);
    // Letters are typed with the arrows still free; the points of the launcher are 360 for the height of the screen.
    Keys { up: i.up, down: i.down, left: i.left, right: i.right, ok: i.ok, back: i.back || i.away, page_up: i.page_up, page_down: i.page_down, erase: i.erase, delete, tab: i.menu, text: i.text.clone(), key: i.key.is_some(), pad: i.pad.is_some(), mouse: i.mouse.map(|[x, y]| (x as f32 * 16.0 / 9.0, y as f32 * 16.0 / 9.0)), click: i.click }
}

#[derive(PartialEq, Debug)]
pub enum Choice { Stay, Resume, Save(usize), Load(usize), Reset, Quit }
/// Menu shown over a paused game.
pub struct Pause { board: Board, game: Game, /** Cheat codes of the game. */ pub cheats: Vec<Cheat> }
/// Its saved states, its name, and its cover among the pictures.
struct Game { slots: Slots, title: String, cover: String }
impl Game {
    fn info<'a>(&'a self, page: Page, rows: Vec<Row>, c: &Config, (book, art): (&'a Book, &'a Pictures), clock: &Clock) -> Info<'a> {
        let picture = |name: &str| art.get(name).and_then(|p| p.as_ref());
        let shots = self.slots.iter().map(|s| s.as_ref().map(|s| Shot { dots: &s.shot, wide: s.wide, age: s.age })).collect();
        let prizes = if page != Page::Success || c.token.is_empty() { vec![] } else {
            book.list.iter().map(|t| Prize { title: &t.title, text: &t.text, points: t.points, got: t.got, badge: picture(&t.badge), known: t.trigger.is_some(), far: t.trigger.as_ref().and_then(|t| t.measured).map(|(n, of)| (n as u64, of as u64)) }).collect()
        };
        Info { title: &self.title, cover: picture(&self.cover), played: Some(clock.told()), rows, shots, prizes, won: (!book.list.is_empty()).then(|| (book.got(), book.list.len())), kept: c.resume }
    }
}
impl Pause {
    /// `slot`: the last place used. `pad`: opened with one.
    pub fn new(title: String, cover: String, slots: Slots, slot: usize, cheats: Vec<Cheat>, c: &Config, pad: bool) -> Pause {
        let mut board = Board::new(&[Page::Resume, Page::States, Page::Picture, Page::Smooth, Page::Sound, Page::Controls, Page::Codes, Page::Success, Page::Restart, Page::Quit], true, c, pad);
        board.menu.last = slot;
        Pause { board, game: Game { slots, title, cover }, cheats }
    }
    pub fn update(&mut self, i: &Input, c: &mut Config, seen: (&Book, &Pictures), clock: &Clock) -> Choice {
        // From anywhere, straight back to the game.
        if i.toggle { return Choice::Resume; }
        let waited = self.board.wait(i, c);
        let (what, rows): (Vec<_>, _) = self.board.lines(c, &self.cheats).into_iter().unzip();
        let info = self.game.info(self.board.menu.page(), rows, c, seen, clock);
        let act = self.board.menu.update(&keys(i, waited), &info);
        match act {
            Act::Close => Choice::Resume, Act::Save(k) => Choice::Save(k), Act::Load(k) => Choice::Load(k), Act::Restart => Choice::Reset, Act::Quit => Choice::Quit,
            act => { self.board.apply(act, &what, c, &mut self.cheats); Choice::Stay }
        }
    }
    /// Pictures to look for: the badges on the screen and just below.
    pub fn wanted(&self, c: &Config, book: &Book) -> Vec<String> {
        let rows: Vec<Row> = self.board.lines(c, &self.cheats).into_iter().map(|l| l.1).collect();
        let seen = self.board.menu.seen(&rows);
        [&self.game.cover].into_iter().chain(book.list.iter().skip(seen.start).take(seen.len()).map(|t| &t.badge)).filter(|n| !n.is_empty()).cloned().collect()
    }
    pub fn moves(&self) -> bool { self.board.moves() }
    /// Over the picture of the game, `wide` dots wide.
    pub fn draw(&self, dots: &mut [u32], wide: usize, c: &Config, seen: (&Book, &Pictures), clock: &Clock) {
        let rows = self.board.lines(c, &self.cheats).into_iter().map(|l| l.1).collect();
        self.board.menu.draw(dots, wide, &self.game.info(self.board.menu.page(), rows, c, seen, clock));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ra::Trophy, ui::{pad_jobs, unused, Slot, Waiting}};
    struct Player { p: Pause, c: Config, b: Book }
    impl Player {
        fn new(slots: Slots, cheats: &str) -> Player { let c = Config::default(); Player { p: Pause::new("Jeu".into(), String::new(), slots, 0, cheats::read(cheats), &c, false), c, b: Book::default() } }
        fn act(&mut self, f: impl Fn(&mut Input)) -> Choice {
            let mut i = Input::default(); f(&mut i);
            let (art, clock) = (Pictures::new(), Clock::default());
            let r = self.p.update(&i, &mut self.c, (&self.b, &art), &clock);
            self.p.draw(&mut vec![0; 160 * 90], 160, &self.c, (&self.b, &art), &clock);
            r
        }
        fn open(&mut self, page: Page) { while self.p.board.menu.page() != page { self.act(|i| i.down = true); } self.act(|i| i.ok = true); }
        fn to(&mut self, line: Line) { let k = self.p.board.lines(&self.c, &self.p.cheats).iter().position(|l| l.0 == line).unwrap(); while self.p.board.menu.row() != k { self.act(|i| i.down = true); } }
        fn pages(&self) -> Vec<Page> { vec![Page::States, Page::Picture, Page::Smooth, Page::Sound, Page::Controls, Page::Codes, Page::Success] }
    }

    #[test]
    fn settings_survive_a_restart() {
        let mut p = Player::new(Default::default(), "");
        p.c.dir = "C:\\Jeux = SMS".into();
        p.open(Page::Picture);
        assert_eq!(p.act(|i| i.left = true), Choice::Stay);
        p.to(Line::Set(Set::Full)); p.act(|i| i.ok = true);
        assert!(p.c.filter == 2 && !p.c.full);
        p.act(|i| i.back = true); p.open(Page::Sound); p.act(|i| i.left = true);
        p.act(|i| i.back = true); p.open(Page::Controls);
        // Up = Q for the first player, S for the second; F1 stays the key of the menu, and Escape leaves the key as it was.
        p.act(|i| i.ok = true); p.act(|i| i.key = Some(0x51));
        p.act(|i| i.ok = true); p.act(|i| i.key = Some(0x70)); p.act(|i| (i.key, i.back) = (Some(0x1B), true));
        p.act(|i| i.right = true); p.act(|i| i.ok = true); p.act(|i| i.key = Some(0x53));
        assert!(p.c.volume == 9 && p.c.keys[0] == 0x51 && p.c.keys[6] == 0x53 && p.c.keys.iter().filter(|&&k| k == 0).count() == N - 2);
        p.act(|i| i.erase = true);
        assert_eq!(p.c.keys[6], 0);
        // Pads: the first button is the fifth one, X repeats it.
        p.act(|i| i.left = true);
        p.to(Line::Job(0)); p.act(|i| i.ok = true); p.act(|i| (i.ok, i.pad) = (true, Some(4)));
        p.to(Line::Job(3)); p.act(|i| i.ok = true); p.act(|i| i.pad = Some(2));
        assert!(p.c.pad == [[5, 0, 0, 3, 0], [0; JOBS]] && pad_jobs(&p.c.pad[0]) == [16, 10, 512, 4, 0] && pad_jobs(&p.c.pad[1]) == [5, 10, 512, 0, 0]);
        // The left trigger given by the second player still goes back in time for the first.
        let own = [[0; JOBS], [7, 0, 0, 0, 0]];
        assert!(unused(&own, &[64, 0], 6) && !unused(&own, &[0, 64], 6) && unused(&own, &[0, 128], 7) && !unused(&own, &[64, 64], 7));
        // Connecting: the password goes to the server only.
        p.act(|i| i.back = true); p.open(Page::Success);
        p.act(|i| i.text = "Moi".into()); p.act(|i| i.ok = true); p.act(|i| i.text = "secrets".into()); p.act(|i| i.erase = true); p.act(|i| i.ok = true); p.act(|i| i.ok = true);
        assert!(p.c.ask == Some(("Moi".into(), "secret".into())) && !p.c.write().contains("secret"));
        p.act(|i| i.back = true);
        assert_eq!(p.act(|i| i.back = true), Choice::Resume);
        let mut c = p.c;
        (c.ask, c.said) = (None, String::new());
        (c.user, c.token) = ("Moi".into(), "abc".into());
        c.waiting.push(Waiting { user: "Moi".into(), id: 5, hash: "ff".into(), when: 9 });
        assert!(Config::read(&c.write()) == c);
        // Everything but the keys and the account goes back as it was.
        Set::Reset.change(&mut c, false);
        assert!(c.filter == 0 && c.volume == 10 && c.token == "abc" && c.keys[0] == 0x51 && c.pad[0][0] == 5);
    }

    #[test]
    fn the_new_settings_are_kept_and_old_files_still_load() {
        // Without the new lines, as written by earlier versions: nothing changes.
        let old = Config::read("filtre=1\nrapide=2\nstick=3\n");
        assert!(old.force == 2 && !old.exact && old.rest && old.resume);
        let mut c = Config::default();
        for s in [Set::Force, Set::Exact, Set::Rest, Set::Resume] { s.change(&mut c, false); }
        assert!(c.force == 0 && c.exact && !c.rest && !c.resume);
        assert!(Config::read(&c.write()) == c);
        // The picture may be the game's own; pausing and resuming are not.
        let t = c.game();
        assert!(t.contains("lissage=0\n") && t.contains("entiers=1\n") && !t.contains("pause=") && !t.contains("reprise="));
        Set::Reset.change(&mut c, false);
        assert!(c.force == 2 && !c.exact && c.rest && c.resume);
        assert_eq!(help().map(|h| h[1]).iter().filter(|k| ["F6", "F8", "F9", "F12"].contains(k)).count(), 4);
    }

    #[test]
    fn every_setting_has_a_line_that_changes_it() {
        for english in [false, true] {
            lang::set(english);
            let mut p = Player::new(Default::default(), "");
            p.c.english = english;
            p.c.enter(None);
            for page in p.pages() {
                p.act(|i| i.back = true);
                p.open(page);
                for (k, (line, row)) in p.p.board.lines(&p.c, &[]).into_iter().enumerate() {
                    if let Line::Set(s) = line {
                        assert!(!row.name.is_empty() && !row.about.is_empty());
                        let mut first = p.c.clone();
                        first.volume = 5;
                        let mut c = first.clone();
                        let act = if let Is::Level(v) = row.is { Act::Level(k, v / 3) } else { Act::Change(k, false) };
                        p.p.board.apply(act, &vec![line; k + 1], &mut c, &mut vec![]);
                        assert!(s == Set::Reset || c != first, "{s:?}");
                        lang::set(english);
                    }
                }
            }
        }
    }

    #[test]
    fn f1_leaves_from_any_page_and_the_game_is_not_lost_at_once() {
        let mut p = Player::new(Default::default(), "");
        for page in p.pages() { p.open(page); assert_eq!(p.act(|i| i.toggle = true), Choice::Resume); p.act(|i| i.back = true); }
        p.open(Page::Restart);
        assert_eq!(p.act(|i| i.ok = true), Choice::Reset);
        p.open(Page::Quit);
        assert_eq!(p.act(|i| i.ok = true), Choice::Quit);
        // In the launcher, the folder is for the launcher.
        let mut b = Board::launcher(&p.c, false);
        let mut act = |f: fn(&mut Input)| { let mut i = Input::default(); f(&mut i); b.update(&i, &mut p.c) };
        act(|i| i.down = true); act(|i| i.ok = true);
        assert_eq!((act(|i| i.ok = true), act(|i| i.toggle = true)), (Wish::Folder, Wish::Close));
    }

    #[test]
    fn a_state_goes_to_its_place() {
        let slot = || Some(Slot { shot: vec![0x123456; 160 * 144], wide: 160, age: 90 });
        let mut p = Player::new([slot(), None, slot(), None, None, None], "");
        p.open(Page::States);
        assert_eq!(p.p.board.menu.shot(), Some(0));
        p.act(|i| i.right = true);
        // Nothing to load in the second place: it can only be filled.
        assert_eq!((p.p.board.menu.shot(), p.act(|i| i.ok = true)), (Some(1), Choice::Save(1)));
        p.act(|i| i.right = true); p.act(|i| i.ok = true);
        assert_eq!(p.act(|i| i.ok = true), Choice::Load(2));
        p.act(|i| i.right = true);
        assert_eq!(p.act(|i| i.ok = true), Choice::Save(2));
        // The badges in sight, after the cover.
        (p.p.game.cover, p.c.token) = ("0/Jeu".into(), "abc".into());
        p.b = Book { game: 1, title: "Jeu".into(), icon: "Images/1".into(), list: (0..30).map(|n| Trophy { id: n, title: format!("Succès {n}"), text: "Une description plutôt longue".into(), points: 5, badge: "1".into(), got: n % 3 == 0, trigger: None }).collect() };
        p.act(|i| i.back = true); p.act(|i| i.back = true);
        p.open(Page::Success);
        for _ in 0..40 { p.act(|i| i.down = true); }
        assert_eq!(p.p.wanted(&p.c, &p.b)[..2], ["0/Jeu", "1"]);
    }

    #[test]
    fn a_cheat_code_is_typed_then_deleted() {
        let mut p = Player::new(Default::default(), "0100:07 Un nom vraiment trop long pour tenir sur la ligne\n- BONJOUR");
        let codes = |p: &Player| cheats::write(&p.p.cheats);
        p.open(Page::Codes);
        p.act(|i| i.ok = true);
        assert!(codes(&p).starts_with("- 0100:07 Un"));
        // A wrong one is not added.
        p.to(Line::Code); p.act(|i| i.text = "c0a1:".into()); p.to(Line::Add); p.act(|i| i.ok = true);
        assert_eq!(codes(&p).lines().count(), 2);
        p.to(Line::Code); p.act(|i| i.text = " 03".into()); p.act(|i| i.ok = true); p.act(|i| i.text = "Vies infinies".into()); p.act(|i| i.ok = true); p.act(|i| i.ok = true);
        assert!(codes(&p).ends_with("- BONJOUR\nC0A1:03 Vies infinies\n"));
        p.to(Line::Cheat(1)); p.act(|i| i.key = Some(0x2E)); p.to(Line::Cheat(0)); p.act(|i| i.erase = true);
        assert_eq!(codes(&p), "C0A1:03 Vies infinies\n");
    }
}
