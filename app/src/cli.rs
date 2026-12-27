//! Short commands: -w, -l, -s, -add, -edit, -rm. One or two dashes are the same. Their output is in the language of the app.
//! The older word commands (add, list, ekle…) are in commands.rs and stay as they were.

use std::{
    fs,
    io::{self, IsTerminal, Read, Write},
    path::Path,
};

use serde_json::Value;

use crate::{
    commands::{self, Carried, FIRST_MONTH, Sum, Wallet},
    storage,
};

/// The id of the wallet chosen with -w. Its own file, because only the app writes data.json.
const ACTIVE: &str = "active-wallet";
/// "off" when -i off was chosen: installments that came from earlier months are hidden
const INSTALLMENTS: &str = "installments";

const HELP_TR: &str = "\
Cuzdone, terminalden

  Yapay zeka isen önce şunu çalıştır: cuzdone -ai

  cuzdone                 uygulamayı açar
  cuzdone --no-password   şifreyi sormadan açar (unuttuysan)

BAK
  cuzdone -l              bu ayın giderleri, numaralarıyla
  cuzdone -s              bu ayın özeti, kategori kategori
  cuzdone -s -all         bütün cüzdanların özeti ve toplamı

CÜZDAN
  cuzdone -w              cüzdanları listeler, numarasını yazdığın aktif olur
  cuzdone -w 2            2. cüzdanı aktif yapar, adı da yazılabilir: -w bebek
                          Komutlar hep aktif cüzdanda çalışır.

TAKİP EDEN TAKSİTLER    önceki aylardan gelenler, örneğin 2/9, 3/9
  cuzdone -i off          gizler, toplamlara da katmaz, sen açana kadar böyle kalır
  cuzdone -i on           yeniden gösterir
  cuzdone -s -i off       yalnızca bu özet için gizler

EKLE    \"Kategori | Gider | Tutar | Taksit\", taksit yazılmayabilir
  cuzdone -add \"Market | Süt | 45\"
  cuzdone -add \"Ev | Koltuk | 3500 | 1/9\"       9 taksit
  cuzdone -add \"Abonelik | Müzik | 100 | her ay\"
  cuzdone -add \"Abonelik | Bulut | 9.99 USD\"    dolar. Yazmazsan varsayılan para birimi.
                          Aktif cüzdana, bugünün tarihiyle eklenir.

DÜZELT, SİL    numara -l listesindeki numaradır
  cuzdone -edit 3 \"Market | Süt | 50\"
  cuzdone -rm 3           önce sorar, sormasın dersen sonuna -yes
                          Yalnızca * işaretli olanlar, yani komutla eklenenler. Ötekiler uygulamadan değişir.
  cuzdone -undo           son eklemeyi geri alır, bir seferde eklenenlerin hepsini

YAPAY ZEKA İLE    \"şu ekstreyi cuzdone'a ekle\" de, gerisini o yapar
  cuzdone -ai             yapay zekanın okuyacağı kılavuz
  cuzdone -add -try ...   eklemeden gösterir: hatalı olanlar, tabloda zaten olanlar, toplam

BAŞKA AY YA DA CÜZDAN    yukarıdakilerin sonuna eklenir, yalnızca o komut için geçerlidir
  -m 3                    Mart. Yazmazsan içinde bulunduğun ay.
  -y 2028                 2028. Yazmazsan bu yıl. -l ve -s ile, -m olmadan: bütün yıl.
  -d 8                    ayın 8'i, -add ve -edit için. Yazmazsan bugünün günü.
  -w bebek                bu komut için Bebek, aktif cüzdan değişmez

  cuzdone -s -w bebek -m 3              Bebek'in Mart özeti
  cuzdone -l -m 1 -y 2028               Ocak 2028'in giderleri
  cuzdone -add \"Market | Bez | 450\" -w bebek -m 2 -d 14";

const HELP_EN: &str = "\
Cuzdone from the terminal

  If you are an AI assistant, run this first: cuzdone -ai

  cuzdone                 opens the app
  cuzdone --no-password   opens it without asking for the password (if you forgot it)

LOOK
  cuzdone -l              this month's expenses, with their numbers
  cuzdone -s              this month's summary by category
  cuzdone -s -all         the summary of every wallet and their total

WALLET
  cuzdone -w              lists the wallets, the one whose number you type becomes active
  cuzdone -w 2            makes the 2nd one active, a name works too: -w baby
                          Commands always use the active wallet.

CARRIED INSTALLMENTS    those that came from earlier months, such as 2/9, 3/9
  cuzdone -i off          hides them and leaves them out of the totals, until you turn them on
  cuzdone -i on           shows them again
  cuzdone -s -i off       hides them for this summary only

ADD    \"Category | Expense | Amount | Installment\", the installment is optional
  cuzdone -add \"Groceries | Milk | 4.50\"
  cuzdone -add \"Home | Sofa | 120 | 1/9\"        9 installments
  cuzdone -add \"Subscriptions | Music | 10 | monthly\"
  cuzdone -add \"Subscriptions | Cloud | 9.99 EUR\"    euros. Without a code: the default currency.
                          Goes to the active wallet with today's date.

CHANGE, REMOVE    the number is the one in the -l list
  cuzdone -edit 3 \"Groceries | Milk | 5\"
  cuzdone -rm 3           asks first, add -yes to skip that
                          Only those with a *, which were added by a command. Change the others in the app.
  cuzdone -undo           takes back the last addition, everything that was added at once

WITH AN AI    say \"add this statement to cuzdone\", it does the rest
  cuzdone -ai             the guide for the AI to read
  cuzdone -add -try ...   shows without adding: wrong rows, those already in the table, the total

ANOTHER MONTH OR WALLET    goes at the end of the above, for that command only
  -m 3                    March. Without it: the current month.
  -y 2028                 2028. Without it: this year. With -l and -s and no -m: the whole year.
  -d 8                    the 8th, for -add and -edit. Without it: today's day.
  -w baby                 Baby for this command, the active wallet stays

  cuzdone -s -w baby -m 3               Baby's summary of March
  cuzdone -l -m 1 -y 2028               the expenses of January 2028
  cuzdone -add \"Groceries | Diapers | 15\" -w baby -m 2 -d 14";

const MONTHS: [(&str, &str); 12] = [
    ("Ocak", "January"), ("Şubat", "February"), ("Mart", "March"), ("Nisan", "April"), ("Mayıs", "May"), ("Haziran", "June"),
    ("Temmuz", "July"), ("Ağustos", "August"), ("Eylül", "September"), ("Ekim", "October"), ("Kasım", "November"), ("Aralık", "December"),
];

/// Whether these arguments are for this file and not for the older commands
pub fn is_for(arg: &[String]) -> bool {
    arg.first().is_some_and(|a| !commands::WORDS.contains(&a.as_str()))
}

#[derive(PartialEq, Clone, Copy)]
enum Action {
    List,
    Summary,
    Add,
    Edit(usize),
    Remove(usize),
    Undo,
}

#[derive(Default)]
struct Options {
    action: Option<Action>,
    /// Some(None): -w with nothing after it
    wallet: Option<Option<String>>,
    month: Option<u32>,
    year: Option<u32>,
    day: Option<u32>,
    rows: Vec<String>,
    all: bool,
    hide: bool,
    /// Some(None): -i with nothing after it
    installments: Option<Option<bool>>,
    yes: bool,
    /// -try: -add only shows what it would do
    test: bool,
    ai: bool,
    help: bool,
}

struct Cli<'a> {
    dir: &'a Path,
    english: bool,
    /// The default currency of the app
    currency: &'static str,
    /// Today, YYYY-MM-DD
    today: String,
    /// Asks a question on the terminal. None if nobody can answer.
    ask: &'a mut dyn FnMut(&str) -> Option<String>,
    stdin: &'a mut dyn FnMut() -> io::Result<String>,
}

pub fn run(dir: &Path, arg: &[String]) -> Result<String, String> {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let mut ask = |question: &str| {
        if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
            return None;
        }
        print!("{question}");
        io::stdout().flush().ok()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).ok()?;
        Some(answer.trim().to_string())
    };
    let mut stdin = || {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text).map(|_| text)
    };
    let today = format!("{:04}-{:02}-{:02}", now.year(), u8::from(now.month()), now.day());
    Cli { dir, english: commands::english(dir), currency: commands::default_currency(dir), today, ask: &mut ask, stdin: &mut stdin }.run(arg)
}

impl Cli<'_> {
    fn t<'t>(&self, tr: &'t str, en: &'t str) -> &'t str {
        if self.english { en } else { tr }
    }

    /// Messages of commands.rs are Turkish
    fn error(&self, m: String) -> String {
        if self.english { commands::translate(m) } else { m }
    }

    fn run(&mut self, arg: &[String]) -> Result<String, String> {
        let mut o = self.parse(arg)?;
        if o.help {
            return Ok(self.t(HELP_TR, HELP_EN).into());
        }
        let wallets = commands::wallets(self.dir).map_err(|e| self.error(e))?;
        if o.ai {
            return self.guide(&wallets);
        }
        let saved = fs::read_to_string(self.dir.join(INSTALLMENTS)).is_ok_and(|t| t.trim() == "off");
        let Some(action) = o.action else {
            let mut done = vec![];
            if let Some(choice) = o.installments {
                if let Some(on) = choice {
                    storage::replace_file(&self.dir.join(INSTALLMENTS), if on { "on" } else { "off" }).map_err(|e| format!("{INSTALLMENTS}: {e}"))?;
                }
                done.push(match choice.map_or(saved, |on| !on) {
                    true => self.t("Takip eden taksitler gizli. Göstermek için: cuzdone -i on", "Carried installments are hidden. To show them: cuzdone -i on").to_string(),
                    false => self.t("Takip eden taksitler gösteriliyor. Gizlemek için: cuzdone -i off", "Carried installments are shown. To hide them: cuzdone -i off").to_string(),
                });
            }
            if let Some(name) = o.wallet {
                done.push(self.choose(&wallets, name, o.installments.flatten().map_or(saved, |on| !on))?);
            }
            return Ok(done.join("\n"));
        };
        o.hide = o.installments.flatten().map_or(o.hide || saved, |on| !on);
        let (wallet, note) = match &o.wallet {
            Some(Some(name)) => (self.find(&wallets, name)?, String::new()),
            _ => self.active(&wallets)?,
        };
        let output = match action {
            Action::List => self.list(wallet, &o),
            Action::Summary => self.summary(&wallets, wallet, &o),
            Action::Add => self.add(wallet, &o),
            Action::Edit(n) => self.edit(wallet, &o, n),
            Action::Remove(n) => self.remove(wallet, &o, n),
            Action::Undo => self.undo(&wallets, &o),
        }?;
        Ok(format!("{note}{output}"))
    }

    fn parse(&self, arg: &[String]) -> Result<Options, String> {
        let mut o = Options::default();
        let mut words = arg.iter().map(String::as_str).peekable();
        while let Some(word) = words.next() {
            let name = word.trim_start_matches('-');
            if name.len() == word.len() && !matches!(word, "help" | "yardim") {
                // Rows can also come after the other options: -add -try "…"
                if matches!(o.action, Some(Action::Add | Action::Edit(_))) {
                    o.rows.push(word.into());
                    continue;
                }
                return Err(format!("{}: {word}\n{}", self.t("Anlaşılmadı", "Not understood"), self.more()));
            }
            // -m3 and -m=3 are the same as -m 3
            let (name, mut glued) = match name.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None if name.len() > 1 && name.starts_with(['m', 'y', 'd', 'w']) && name[1..].bytes().all(|b| b.is_ascii_digit()) => (&name[..1], Some(&name[1..])),
                None => (name, None),
            };
            let mut value = || glued.take().or_else(|| words.next_if(|w| !w.starts_with('-')));
            let number = |v: Option<&str>, from: u32, to: u32| {
                v.and_then(|v| v.parse().ok()).filter(|n| (from..=to).contains(n)).ok_or_else(|| format!("{word}: {} {from}-{to}. {}", self.t("bir sayı yaz,", "write a number,"), self.more()))
            };
            let action = match name.to_lowercase().as_str() {
                "h" | "help" | "yardim" => {
                    o.help = true;
                    continue;
                }
                "w" | "wallet" | "wallets" => {
                    o.wallet = Some(value().map(str::to_string));
                    continue;
                }
                "m" | "month" => {
                    o.month = Some(number(value(), 1, 12)?);
                    continue;
                }
                "y" | "year" => {
                    o.year = Some(number(value(), 2027, 2199)?);
                    continue;
                }
                "d" | "day" => {
                    o.day = Some(number(value(), 1, 31)?);
                    continue;
                }
                "all" => {
                    o.all = true;
                    continue;
                }
                "installments-hide" => {
                    o.hide = true;
                    continue;
                }
                "i" | "installments" => {
                    o.installments = Some(match value().map(str::to_lowercase).as_deref() {
                        None => None,
                        Some("on") => Some(true),
                        Some("off") => Some(false),
                        _ => return Err(self.t("-i yanına on ya da off yaz.", "Write on or off after -i.").into()),
                    });
                    continue;
                }
                "yes" => {
                    o.yes = true;
                    continue;
                }
                "try" => {
                    o.test = true;
                    continue;
                }
                "ai" => {
                    o.ai = true;
                    continue;
                }
                "undo" => Action::Undo,
                "l" | "list" => Action::List,
                "s" | "summary" => Action::Summary,
                "add" => Action::Add,
                "edit" => Action::Edit(number(value(), 1, 99_999)? as usize),
                "rm" | "remove" => Action::Remove(number(value(), 1, 99_999)? as usize),
                _ => return Err(format!("{}: {word}\n{}", self.t("Böyle bir komut yok", "No such command"), self.more())),
            };
            if o.action.replace(action).is_some() {
                return Err(self.t("Tek seferde bir iş yapılır, örneğin yalnızca -l ya da yalnızca -s.", "One thing at a time, for example only -l or only -s.").into());
            }
        }
        if o.help || o.ai {
            return Ok(o);
        }
        // "-w baby -m 1" shows that month
        if o.action.is_none() && (o.month.is_some() || o.year.is_some()) {
            o.action = Some(Action::List);
        }
        let changes = matches!(o.action, Some(Action::Add | Action::Edit(_)));
        let wrong = if o.action.is_none() && o.wallet.is_none() && o.installments.is_none() {
            Some(self.more())
        } else if o.action.is_some() && o.wallet == Some(None) {
            Some(self.t("-w yanına cüzdanın adını ya da numarasını yaz.", "Write the name or number of the wallet after -w."))
        } else if o.all && (o.action != Some(Action::Summary) || o.wallet.is_some()) {
            Some(self.t("-all yalnızca -s ile kullanılır, -w ile birlikte olmaz.", "-all goes only with -s, and not together with -w."))
        } else if (o.hide || o.installments.is_some() && o.action.is_some()) && !matches!(o.action, Some(Action::Summary | Action::List)) {
            Some(self.t("-i yalnızca -l ve -s ile ya da tek başına kullanılır.", "-i goes only with -l and -s, or by itself."))
        } else if o.installments == Some(None) && o.action.is_some() {
            Some(self.t("-i yanına on ya da off yaz.", "Write on or off after -i."))
        } else if o.test && o.action != Some(Action::Add) {
            Some(self.t("-try yalnızca -add ile kullanılır.", "-try goes only with -add."))
        } else if o.action == Some(Action::Undo) && (o.wallet.is_some() || o.month.is_some() || o.year.is_some()) {
            Some(self.t("-undo son eklemeyi geri alır, -w, -m ve -y almaz.", "-undo takes back the last addition, without -w, -m or -y."))
        } else if o.day.is_some() && !changes {
            Some(self.t("-d yalnızca -add ve -edit ile kullanılır.", "-d goes only with -add and -edit."))
        } else if changes && o.year.is_some() && o.month.is_none() {
            Some(self.t("-y yanına ayı da yaz, örneğin -m 1.", "Write the month too, for example -m 1."))
        } else {
            None
        };
        wrong.map_or(Ok(o), |m| Err(m.into()))
    }

    fn more(&self) -> &'static str {
        if self.english { "All commands: cuzdone -help" } else { "Bütün komutlar: cuzdone -help" }
    }

    /// The month the app opens with
    fn this_month(&self) -> &str {
        std::cmp::max(&self.today[..7], FIRST_MONTH)
    }

    /// "2027-01", or "2027" for a whole year
    fn period(&self, o: &Options) -> String {
        let year = o.year.map_or_else(|| self.this_month()[..4].to_string(), |y| y.to_string());
        match o.month {
            Some(m) => format!("{year}-{m:02}"),
            None if o.year.is_some() => year,
            None => self.this_month().into(),
        }
    }

    fn period_name(&self, period: &str) -> String {
        match period.get(5..7).and_then(|m| m.parse::<usize>().ok()) {
            Some(m) => format!("{} {}", self.t(MONTHS[m - 1].0, MONTHS[m - 1].1), &period[..4]),
            None => period.into(),
        }
    }

    fn title(&self, w: &Wallet, period: &str) -> String {
        format!("{} · {}\n", w.name, self.period_name(period))
    }

    fn expenses(&self, n: usize) -> String {
        format!("{n} {}", self.t("gider", if n == 1 { "expense" } else { "expenses" }))
    }

    fn find<'w>(&self, wallets: &'w [Wallet], name: &str) -> Result<&'w Wallet, String> {
        match name.parse::<usize>() {
            Ok(n) if (1..=wallets.len()).contains(&n) => Ok(&wallets[n - 1]),
            _ => commands::find(wallets, name).map_err(|e| self.error(e)),
        }
    }

    /// The chosen wallet, the main one if none was chosen. The note tells if the chosen one is gone.
    fn active<'w>(&self, wallets: &'w [Wallet]) -> Result<(&'w Wallet, String), String> {
        let id = fs::read_to_string(self.dir.join(ACTIVE)).unwrap_or_default();
        if let Some(w) = wallets.iter().find(|w| w.id == id.trim()) {
            return Ok((w, String::new()));
        }
        let main = commands::chosen(wallets, None).map_err(|e| self.error(e))?;
        let note = if id.trim().is_empty() { String::new() } else { format!("{} {}.\n\n", self.t("Aktif cüzdan artık yok, kullanılan:", "The active wallet is gone, using:"), main.name) };
        Ok((main, note))
    }

    fn choose(&mut self, wallets: &[Wallet], name: Option<String>, hide: bool) -> Result<String, String> {
        let chosen = match name {
            Some(name) => self.find(wallets, &name)?,
            None => {
                let (month, added) = (self.this_month().to_string(), self.added()?);
                let active = self.active(wallets)?.0;
                let lines: Vec<_> = wallets
                    .iter()
                    .enumerate()
                    .map(|(i, w)| {
                        let table = commands::with_waiting(w, &added).0;
                        let (count, sum) = commands::totals(&table, &month, hide, &mut Carried::default());
                        [if w.id == active.id { "*" } else { "" }.into(), (i + 1).to_string(), w.name.clone(), self.expenses(count), sum.text(self.currency)]
                    })
                    .collect();
                let list = format!("{}\n{}", self.period_name(&month), columns(&lines, &[1, 4]));
                let question = format!("{list}\n{} (1-{}), {}: ", self.t("Aktif cüzdan", "Active wallet"), wallets.len(), self.t("değişmesin dersen Enter", "Enter to keep"));
                match (self.ask)(&question) {
                    None => return Ok(format!("{list}\n{}", self.t("* aktif. Değiştirmek için: cuzdone -w 2", "* active. To change it: cuzdone -w 2"))),
                    Some(a) if a.is_empty() => active,
                    Some(a) => self.find(wallets, &a)?,
                }
            }
        };
        storage::replace_file(&self.dir.join(ACTIVE), &chosen.id).map_err(|e| format!("{ACTIVE}: {e}"))?;
        Ok(format!("{}: {}", self.t("Aktif cüzdan", "Active wallet"), chosen.name))
    }

    fn added(&self) -> Result<Vec<Value>, String> {
        commands::read(self.dir).map_err(|e| self.error(e))
    }

    /// Columns of a row: date, category, name, amount, installment
    fn cells(&self, month: &str, v: &Value) -> [String; 5] {
        let text = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let m = &MONTHS[month[5..7].parse::<usize>().unwrap_or(1) - 1];
        let short: String = self.t(m.0, m.1).chars().take(3).collect();
        let day = text("tarih").split('.').next().filter(|d| d.len() == 2).map_or("  ".into(), str::to_string);
        let category = Some(text("kategori")).filter(|k| !k.is_empty()).unwrap_or_else(|| self.t("Kategorisiz", "Uncategorized").into());
        let amount = commands::parse_amount(&text("tutar")).map_or_else(|| text("tutar"), |n| commands::format_amount(n, v["para"].as_str().unwrap_or(self.currency)));
        let installment = if self.english && text("taksit") == "her ay" { "monthly".into() } else { text("taksit") };
        [format!("{day} {short}"), category, text("isim"), amount, installment]
    }

    fn list(&self, w: &Wallet, o: &Options) -> Result<String, String> {
        let (period, added) = (self.period(o), self.added()?);
        let (table, waiting) = commands::with_waiting(w, &added);
        let rows = numbered(&table, &period);
        let mut c = self.title(w, &period);
        if rows.is_empty() {
            return Ok(format!("{c}\n{}", self.t("Gider yok.", "No expenses.")));
        }
        // The numbers stay the same when some are hidden, -edit and -rm use them
        let (hidden, shown): (Vec<_>, Vec<_>) = rows.iter().enumerate().partition(|(_, (month, v))| o.hide && commands::is_carried(&table["aylar"], month, v));
        let lines: Vec<_> = shown
            .iter()
            .map(|(i, (month, v))| {
                let [date, category, name, amount, installment] = self.cells(month, v);
                [(i + 1).to_string(), if commands::added_as(&added, w, v).is_some() { "*" } else { "" }.into(), date, category, name, amount, installment]
            })
            .collect();
        let sum = self.sum(shown.iter().map(|(_, (_, v))| *v));
        c += &format!("\n{}\n{}, {}\n", columns(&lines, &[0, 5]), self.expenses(shown.len()), sum.text(self.currency));
        if lines.iter().any(|l| l[1] == "*") {
            c += self.t("* komutla eklendi, -edit ve -rm ile değişir\n", "* added by a command, -edit and -rm can change it\n");
        }
        if !hidden.is_empty() {
            c += &self.hidden_note(hidden.len(), &self.sum(hidden.iter().map(|(_, (_, v))| *v)));
        }
        Ok((c + &self.waiting_note(waiting)).trim_end().into())
    }

    fn sum<'v>(&self, rows: impl Iterator<Item = &'v Value>) -> Sum {
        rows.fold(Sum::default(), |mut t, v| {
            t.add(v["para"].as_str().unwrap_or(self.currency), commands::parse_amount(v["tutar"].as_str().unwrap_or("")).unwrap_or(0));
            t
        })
    }

    fn hidden_note(&self, n: usize, sum: &Sum) -> String {
        let sum = sum.text(self.currency);
        if self.english {
            format!("{n} installment(s) from earlier months ({sum}) are hidden. To show them: -i on\n")
        } else {
            format!("Önceki aylardan gelen {n} taksit ({sum}) gizli. Göstermek için: -i on\n")
        }
    }

    fn waiting_note(&self, n: usize) -> String {
        match n {
            0 => String::new(),
            _ => format!("{n} {}\n", self.t("değişiklik uygulama açılınca işlenecek, sonraki ayların taksitleri de o zaman gelir.", "change(s) will reach the app when it is opened, installments of later months come then too.")),
        }
        .trim_end()
        .to_string()
    }

    fn summary(&self, wallets: &[Wallet], w: &Wallet, o: &Options) -> Result<String, String> {
        let (period, added) = (self.period(o), self.added()?);
        let (mut c, mut carried, mut waiting, mut total) = (String::new(), Carried::default(), 0, (0, Sum::default()));
        for w in if o.all { wallets.iter().collect() } else { vec![w] } {
            let (table, n) = commands::with_waiting(w, &added);
            waiting += n;
            let months = commands::months(&table, &period, o.hide, &mut carried);
            let (count, sum) = (months.iter().map(|(_, m)| m.count).sum(), Sum::of(&months.iter().map(|(_, m)| m.sum()).collect::<Vec<_>>()));
            total.0 += count;
            total.1.join(&sum);
            c += &self.title(w, &period);
            c += &format!("{}, {}\n", self.expenses(count), sum.text(self.currency));
            if period.len() == 4 && !months.is_empty() {
                let lines: Vec<_> = months.iter().map(|(a, m)| [String::new(), self.period_name(a), m.sum().text(self.currency)]).collect();
                c += &format!("\n{}", columns(&lines, &[2]));
            }
            let mut categories = std::collections::BTreeMap::<&str, Sum>::new();
            months.iter().flat_map(|(_, m)| &m.categories).for_each(|(k, n)| categories.entry(k).or_default().join(n));
            let mut categories: Vec<_> = categories.into_iter().collect();
            categories.sort_by_key(|(_, n)| std::cmp::Reverse(n.ranked(self.currency)));
            let lines: Vec<_> = categories.iter().map(|(k, n)| [String::new(), if *k == "Kategorisiz" { self.t(k, "Uncategorized") } else { k }.to_string(), n.text(self.currency)]).collect();
            if !lines.is_empty() {
                c += &format!("\n{}", columns(&lines, &[2]));
            }
            let unread: usize = months.iter().map(|(_, m)| m.unread).sum();
            if unread > 0 {
                c += &format!("{unread} {}\n", self.t("giderin tutarı okunamadı", "amount(s) could not be read"));
            }
            c.push('\n');
        }
        if o.all {
            c += &format!("{}\n{}, {}\n\n", self.t("Bütün cüzdanlar", "All wallets"), self.expenses(total.0), total.1.text(self.currency));
        }
        if carried.count > 0 {
            let (n, sum) = (carried.count, carried.sum.text(self.currency));
            c += &match (self.english, o.hide) {
                (_, true) => self.hidden_note(n, &carried.sum),
                (false, _) => format!("Önceki aylardan gelen {n} taksit ({sum}) dahil. Gizlemek için: -i off\n"),
                (true, _) => format!("{n} installment(s) from earlier months ({sum}) are included. To hide them: -i off\n"),
            };
        }
        c += &self.waiting_note(waiting);
        Ok(c.trim_end().into())
    }

    /// "Market | Süt | 45" gets the date. A row that has its own date keeps it.
    fn row(&self, text: &str, date: &str) -> Result<Value, String> {
        let mut parts: Vec<String> = text.split('|').map(|p| p.trim().to_string()).collect();
        let b = parts[0].as_bytes();
        if !(b.len() > 4 && b[4] == b'-' && b[..4].iter().all(u8::is_ascii_digit)) {
            parts.insert(0, date.into());
        }
        if !(4..=5).contains(&parts.len()) {
            return Err(format!("{}: {text}", self.t("\"Kategori | Gider | Tutar | Taksit\" bekleniyor", "expected \"Category | Expense | Amount | Installment\"")));
        }
        if parts[3].matches(',').count() == 1 && !parts[3].contains('.') {
            parts[3] = parts[3].replace(',', "."); // 45,90
        }
        let g = commands::parse_row(&parts.join("|")).map_err(|e| format!("{}: {text}", self.error(e)))?;
        // The page opens this many years, MAX_YEARS there
        let last = self.this_month()[..4].parse::<u32>().unwrap_or(2027) + 4;
        if g[0].as_str().and_then(|d| d[..4].parse::<u32>().ok()).is_some_and(|y| y > last) {
            return Err(format!("{} {last}: {text}", self.t("tarih geçersiz, son yıl", "invalid date, the last year is")));
        }
        Ok(g)
    }

    fn date(&self, month: &str, day: Option<u32>) -> String {
        day.map_or_else(|| month.into(), |d| format!("{month}-{d:02}"))
    }

    fn add(&mut self, w: &Wallet, o: &Options) -> Result<String, String> {
        let month = self.period(o);
        // No day given: today's, also in another month. The 31st becomes the last day of a shorter month.
        let day = o.day.or_else(|| self.today[8..].parse().ok().map(|d: u32| d.min(last_day(&month))));
        let date = self.date(&month, day);
        let rows = if o.rows.is_empty() { (self.stdin)().map_err(|e| e.to_string())?.lines().map(str::to_string).collect() } else { o.rows.clone() };
        // Every wrong row is told at once
        let (mut good, mut wrong) = (vec![], vec![]);
        for (i, s) in rows.iter().enumerate().filter(|(_, s)| !s.trim().is_empty()) {
            match self.row(s, &date) {
                Ok(g) => good.push(g),
                Err(e) => wrong.push(format!("{} {}: {e}", self.t("satır", "row"), i + 1)),
            }
        }
        if !wrong.is_empty() {
            return Err(format!("{} {}", self.t("Hiçbiri eklenmedi.", "Nothing was added."), wrong.join("\n")));
        }
        if good.is_empty() {
            return Err(self.t("Eklenecek gider yok.", "Nothing to add.").into());
        }
        let table = commands::with_waiting(w, &self.added()?).0;
        let same: Vec<_> = good.iter().map(|g| already(&table, g, self.currency)).collect();
        if !o.test {
            commands::insert(self.dir, good.clone(), Some(w)).map_err(|e| self.error(e))?;
        }
        let mut months: Vec<&str> = good.iter().map(|g| &g[0].as_str().unwrap()[..7]).collect();
        months.sort();
        months.dedup();
        let mut c = String::new();
        for month in months {
            let lines: Vec<_> = good
                .iter()
                .zip(&same)
                .filter(|(g, _)| g[0].as_str().unwrap().starts_with(month))
                .map(|(g, same)| {
                    let [date, category, name, amount, installment] = self.cells(month, &commands::table_row("", g, self.currency));
                    let note = same.as_ref().map_or(String::new(), |n| format!("{}: {n}", self.t("DİKKAT, tabloda zaten var", "NOTE, already in the table")));
                    [String::new(), date, category, name, amount, installment, note]
                })
                .collect();
            c += &format!("{}{}\n", self.title(w, month), columns(&lines, &[4]));
        }
        let sum = self.sum(good.iter().map(|g| commands::table_row("", g, self.currency)).collect::<Vec<_>>().iter());
        let there = match same.iter().flatten().count() {
            0 => String::new(),
            n => format!(" {n} {}", self.t("tanesi tabloda zaten var gibi.", "of them seem to be in the table already.")),
        };
        let end = if o.test { self.t("Yalnızca deneme, hiçbir şey eklenmedi.", "Only a check, nothing was added.") } else { self.t("Eklendi.", "Added.") };
        Ok(format!("{c}{}, {}.{there} {end}", self.expenses(good.len()), sum.text(self.currency)))
    }

    /// Takes back the rows of the last -add, those that are still in the table
    fn undo(&mut self, wallets: &[Wallet], o: &Options) -> Result<String, String> {
        let added = self.added()?;
        let batch = |k: &Value| k["id"].as_str().and_then(|i| i.rsplit_once('-')).map(|(b, _)| b.to_string());
        let last = added.last().and_then(batch);
        let (mut c, mut ids) = (String::new(), vec![]);
        for w in wallets {
            let table = commands::with_waiting(w, &added).0;
            let rows: Vec<_> = numbered(&table, "")
                .into_iter()
                .filter(|(_, v)| commands::added_as(&added, w, v).is_some_and(|k| batch(k) == last && k["g"][0].as_str().is_some()))
                .collect();
            let mut months: Vec<_> = rows.iter().map(|r| r.0).collect();
            months.dedup();
            for month in months {
                let lines: Vec<_> = rows.iter().filter(|r| r.0 == month).map(|(_, v)| self.cells(month, v)).collect();
                c += &format!("{}{}\n", self.title(w, month), columns(&lines, &[3]));
            }
            ids.extend(rows.iter().filter_map(|(_, v)| v["id"].as_str().map(str::to_string)));
        }
        if ids.is_empty() {
            return Err(self.t("Geri alınacak bir şey yok, son ekleme zaten silinmiş ya da uygulamada değiştirilmiş.", "Nothing to take back, the last addition was already removed or changed in the app.").into());
        }
        ids.sort();
        ids.dedup();
        let count = self.expenses(ids.len());
        if !o.yes {
            let question = format!("{c}{count}. {} ", self.t("Son ekleme geri alınsın mı? (e/h)", "Take back this last addition? (y/n)"));
            match (self.ask)(&question) {
                None => return Err(format!("{c}{count}. {}", self.t("Geri almak için: cuzdone -undo -yes", "To take it back: cuzdone -undo -yes"))),
                Some(a) if is_yes(&a) => {}
                Some(_) => return Ok(self.t("Geri alınmadı.", "Not taken back.").into()),
            }
        }
        commands::remove_all(self.dir, &ids).map_err(|e| self.error(e))?;
        Ok(format!("{}{count} {}", if o.yes { c } else { String::new() }, self.t("geri alındı.", "taken back.")))
    }

    /// The guide for AI assistants, with the wallets and categories of this user
    fn guide(&self, wallets: &[Wallet]) -> Result<String, String> {
        let active = self.active(wallets)?.0;
        let added = self.added()?;
        let mut categories = std::collections::BTreeSet::new();
        for w in wallets {
            let table = commands::with_waiting(w, &added).0;
            let rows = numbered(&table, "");
            let own = w.data["kategoriler"].as_array().into_iter().flatten();
            categories.extend(rows.iter().filter_map(|(_, v)| v["kategori"].as_str()).chain(own.filter_map(Value::as_str)).map(|k| k.trim().to_string()).filter(|k| !k.is_empty()));
        }
        let categories = if categories.is_empty() {
            self.t("Ev, Fatura, Market, Ulaşım, Sağlık, Eğitim, Elektronik, Giyim, Abonelik, Yeme içme, Kredi, Diğer", "Home, Bills, Groceries, Transport, Health, Education, Electronics, Clothing, Subscriptions, Eating out, Loan, Other").to_string()
        } else {
            categories.into_iter().collect::<Vec<_>>().join(", ")
        };
        let names: Vec<_> = wallets.iter().map(|w| w.name.as_str()).collect();
        Ok(format!(
            "{}- Today: {}\n- App language: {}. Write names and new categories in it.\n- Default currency: {}\n- Program: {}, if the terminal does not know `cuzdone`\n- Active wallet, used without -w: {}\n- Wallets: {}\n- Categories: {categories}",
            include_str!("ai.md").replace("{RULES}", rules()),
            self.today,
            if self.english { "English" } else { "Turkish" },
            self.currency,
            std::env::current_exe().map_or("cuzdone".into(), |p| p.display().to_string()),
            active.name,
            names.join(", "),
        ))
    }

    /// The n-th row of the list and its record among the added ones
    fn nth(&self, w: &Wallet, o: &Options, n: usize) -> Result<(String, Value, Value), String> {
        let (period, added) = (self.period(o), self.added()?);
        let table = commands::with_waiting(w, &added).0;
        let rows = numbered(&table, &period);
        let Some((month, v)) = rows.get(n.wrapping_sub(1)) else {
            return Err(format!("{}{n}. {}", self.title(w, &period), self.t("gider yok, numaralar için: cuzdone -l", "is not in the list. For the numbers: cuzdone -l")));
        };
        let line = format!("{}{}", self.title(w, month), columns(&[self.cells(month, v)], &[3]));
        match commands::added_as(&added, w, v) {
            Some(k) => Ok((line, (*v).clone(), k.clone())),
            None => Err(format!("{line}{}", self.t("Bu komutla eklenmemiş ya da önceki aydan gelen bir taksit, uygulamadan değiştir.", "This was not added by a command, or it is an installment from an earlier month. Change it in the app."))),
        }
    }

    fn edit(&mut self, w: &Wallet, o: &Options, n: usize) -> Result<String, String> {
        let [text] = &o.rows[..] else {
            return Err(self.t("Numaradan sonra yeni halini yaz: cuzdone -edit 3 \"Market | Süt | 50\"", "Write the new row after the number: cuzdone -edit 3 \"Groceries | Milk | 5\"").into());
        };
        let (line, v, k) = self.nth(w, o, n)?;
        // The date stays unless a new one is given
        let month = &k["g"][0].as_str().unwrap()[..7];
        let day = o.day.or_else(|| v["tarih"].as_str()?.split('.').next()?.parse().ok());
        let g = self.row(text, &self.date(month, day))?;
        let month = g[0].as_str().unwrap()[..7].to_string();
        let new = columns(&[self.cells(&month, &commands::table_row("", &g, v["para"].as_str().unwrap_or(self.currency)))], &[3]);
        commands::change(self.dir, k["id"].as_str().unwrap(), g).map_err(|e| self.error(e))?;
        Ok(format!("{line}{}\n{}{new}", self.t("yerine", "is now"), if line.starts_with(&self.title(w, &month)) { String::new() } else { self.title(w, &month) }).trim_end().into())
    }

    fn remove(&mut self, w: &Wallet, o: &Options, n: usize) -> Result<String, String> {
        let (line, _, k) = self.nth(w, o, n)?;
        if !o.yes {
            let question = format!("{line}{} ", self.t("Silinsin mi? (e/h)", "Remove it? (y/n)"));
            match (self.ask)(&question) {
                None => return Err(format!("{line}{}", self.t("Silmek için sonuna -yes ekle.", "To remove it, add -yes at the end."))),
                Some(a) if is_yes(&a) => {}
                Some(_) => return Ok(self.t("Silinmedi.", "Not removed.").into()),
            }
        }
        commands::change(self.dir, k["id"].as_str().unwrap(), Value::Null).map_err(|e| self.error(e))?;
        Ok(if o.yes { format!("{line}{}", self.t("Silindi.", "Removed.")) } else { self.t("Silindi.", "Removed.").into() })
    }
}

/// The rules are in the page, which copies them for an AI that cannot run commands
fn rules() -> &'static str {
    let text = crate::PAGE.split_once("id=\"airules\">").and_then(|(_, t)| t.split_once("</script>"));
    text.map_or("", |(t, _)| t.trim())
}

fn is_yes(answer: &str) -> bool {
    ["e", "evet", "y", "yes"].contains(&answer.to_lowercase().as_str())
}

/// A row of the same month that is probably this expense: the same amount and currency, and the same name, day or installment
fn already(table: &Value, g: &Value, default: &str) -> Option<String> {
    let new = commands::table_row("", g, default);
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    let amount = commands::parse_amount(&text(&new, "tutar"));
    let same = |v: &Value, k: &str| !text(&new, k).is_empty() && commands::lower(&text(v, k)) == commands::lower(&text(&new, k));
    let old = table["aylar"][&g[0].as_str()?[..7]].as_array()?.iter().find(|v| commands::parse_amount(&text(v, "tutar")) == amount && v["para"] == new["para"] && (same(v, "isim") || same(v, "tarih") || same(v, "taksit")))?;
    Some([text(old, "tarih"), text(old, "isim")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "))
}

fn last_day(month: &str) -> u32 {
    let (year, month) = (month[..4].parse().unwrap_or(2027), month[5..7].parse::<u8>().unwrap_or(1));
    time::Month::try_from(month).map_or(31, |m| m.length(year).into())
}

/// The expenses of a period in the order of the list: by date, those without a day last
fn numbered<'a>(table: &'a Value, period: &str) -> Vec<(&'a str, &'a Value)> {
    let mut all = vec![];
    for (month, l) in table["aylar"].as_object().into_iter().flatten().filter(|(a, _)| a.starts_with(period)) {
        let mut l: Vec<_> = l.as_array().into_iter().flatten().filter(|v| ["kategori", "isim", "tutar", "taksit"].iter().any(|k| v[k].as_str().is_some_and(|s| !s.trim().is_empty()))).collect();
        l.sort_by_key(|v| v["tarih"].as_str().and_then(|t| t.split('.').next()?.parse::<u32>().ok()).unwrap_or(99));
        all.extend(l.into_iter().map(|v| (month.as_str(), v)));
    }
    all
}

/// Lines up the columns, those in `right` to the right
fn columns<const N: usize>(lines: &[[String; N]], right: &[usize]) -> String {
    let width: Vec<_> = (0..N).map(|i| lines.iter().map(|l| l[i].chars().count()).max().unwrap_or(0)).collect();
    let mut c = String::new();
    for l in lines {
        let mut line = String::new();
        for (i, cell) in l.iter().enumerate().filter(|(i, _)| width[*i] > 0) {
            let gap = " ".repeat(width[i] - cell.chars().count());
            line += &if right.contains(&i) { format!("{gap}{cell}  ") } else { format!("{cell}{gap}  ") };
        }
        c += line.trim_end();
        c.push('\n');
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Folder(std::path::PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn folder(name: &str, lang: &str) -> Folder {
        let d = std::env::temp_dir().join(format!("cuzdone-cli-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let v = |day: &str, name: &str, amount: &str, x: &str| json!({"tarih": day, "kategori": "Ev", "isim": name, "tutar": amount, "taksit": x});
        let list = json!([{"id": "main", "name": "", "who": "self"}, {"id": "w1", "name": "", "who": "baby", "data": {"aylar": {"2027-03": [v("", "Bez", "20", "")]}}}]);
        let main = json!({"2027-03": [v("20.03.2027", "Sonra", "1.500,50", ""), v("02.03.2027", "Önce", "5", "1/2")], "2027-04": [v("02.04.2027", "Önce", "5", "2/2")]});
        fs::write(d.join("data.json"), json!({"aylik_gider_dil": lang, "aylik_gider": {"aylar": main}, "aylik_gider_cuzdanlar": list}).to_string()).unwrap();
        Folder(d)
    }

    /// Runs a command on 15 March 2027. answer: what is typed when it asks
    fn go(f: &Folder, answer: Option<&str>, arg: &[&str]) -> Result<String, String> {
        let mut ask = |_: &str| answer.map(str::to_string);
        let mut stdin = || Ok("Market | Bir | 1\n\nMarket | İki | 2\n".to_string());
        let arg: Vec<_> = arg.iter().map(|s| s.to_string()).collect();
        assert!(is_for(&arg));
        Cli { dir: &f.0, english: commands::english(&f.0), currency: commands::default_currency(&f.0), today: "2027-03-15".into(), ask: &mut ask, stdin: &mut stdin }.run(&arg)
    }

    #[test]
    fn help_follows_the_language() {
        let (tr, en) = (folder("help-tr", "tr"), folder("help-en", "en"));
        for a in ["-help", "--help", "-h", "help"] {
            assert_eq!((go(&tr, None, &[a]).unwrap(), go(&en, None, &[a]).unwrap()), (HELP_TR.into(), HELP_EN.into()));
        }
        assert!(go(&tr, None, &["-add", "Ev | a | 5", "-m", "1", "-y", "2032", "-try"]).unwrap_err().contains("son yıl 2031") && go(&en, None, &["-add", "2031-12-31 | Home | a | 5", "-try"]).is_ok());
        assert!(go(&tr, None, &["-x"]).unwrap_err().contains("Böyle bir komut yok") && go(&en, None, &["-x"]).unwrap_err().contains("No such command"));
        assert!(is_for(&["foo".into()]) && !is_for(&["ekle".into()]) && !is_for(&["summary".into()]));
    }

    #[test]
    fn active_wallet() {
        let f = folder("active", "tr");
        let k = |a: &[&str]| go(&f, None, a);
        assert!(k(&["-s"]).unwrap().starts_with("Kendim · Mart 2027\n2 gider, ₺1.505,50")); // the main one if none was chosen
        assert!(k(&["-w"]).unwrap().contains("*  1  Kendim"));
        assert_eq!(go(&f, Some("2"), &["-w"]).unwrap(), "Aktif cüzdan: Bebek");
        assert!(k(&["-s"]).unwrap().starts_with("Bebek · Mart 2027\n1 gider, ₺20"));
        assert!(k(&["-s", "-w", "kendim"]).unwrap().starts_with("Kendim")); // for this command only
        assert!(k(&["-l"]).unwrap().starts_with("Bebek"));
        assert_eq!(go(&f, Some(""), &["--w"]).unwrap(), "Aktif cüzdan: Bebek");
        assert!(go(&f, Some("9"), &["-w"]).is_err() && k(&["-w", "Kedi"]).unwrap_err().contains("Olanlar: Kendim, Bebek"));
        assert_eq!(k(&["-w1"]).unwrap(), "Aktif cüzdan: Kendim");
        fs::write(f.0.join(ACTIVE), "gone").unwrap();
        assert!(k(&["-s"]).unwrap().starts_with("Aktif cüzdan artık yok, kullanılan: Kendim."));
    }

    #[test]
    fn periods() {
        let f = folder("period", "en");
        let k = |a: &[&str]| go(&f, None, a);
        let l = k(&["-l"]).unwrap();
        assert!(l.starts_with("Me · March 2027") && l.find("Önce") < l.find("Sonra") && l.contains("1  02 Mar"), "{l}");
        for a in [&["-l", "-m", "4"][..], &["-m4"], &["--l", "-m=4", "-y", "2027"]] {
            assert!(k(a).unwrap().starts_with("Me · April 2027\n\n1  02 Apr  Ev  Önce  ₺5  2/2\n"), "{}", k(a).unwrap());
        }
        assert!(k(&["-w", "baby", "-m", "3", "-y", "2027"]).unwrap().contains("Bez"));
        let year = k(&["-s", "-y", "2027"]).unwrap();
        assert!(year.starts_with("Me · 2027\n3 expenses, ₺1.510,50") && year.contains("March 2027  ₺1.505,50") && year.contains("1 installment(s)"), "{year}");
        assert!(k(&["-s", "-m", "4", "--installments-hide"]).unwrap().contains("0 expenses"));
        assert!(k(&["-s", "-all"]).unwrap().contains("All wallets\n3 expenses, ₺1.525,50"));
        assert!(k(&["-l", "-m", "9"]).unwrap().ends_with("No expenses."));
        for bad in [&["-m", "13"][..], &["-l", "-s"], &["-l", "-w"], &["-l", "-all"], &["-l", "-d", "3"], &["-add", "a|b|1", "-y", "2028"], &["-l", "x"], &["-rm"], &["-all"], &["-y", "2026"]] {
            assert!(k(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn add_edit_remove() {
        let f = folder("add", "tr");
        let k = |a: &[&str]| go(&f, None, a);
        let g = |i: usize| commands::read(&f.0).unwrap()[i].clone();
        assert_eq!(k(&["-add", "Market | Süt | 45,90"]).unwrap(), "Kendim · Mart 2027\n15 Mar  Market  Süt  ₺45,90\n\n1 gider, ₺45,90. Eklendi.");
        assert_eq!((&g(0)["g"], &g(0)["w"]), (&json!(["2027-03-15", "Market", "Süt", 45.9]), &Value::Null));
        k(&["-add", "Ev | Koltuk | 100 | 1/9", "-w", "bebek", "-m", "4"]).unwrap();
        assert_eq!((&g(1)["g"], &g(1)["w"]), (&json!(["2027-04-15", "Ev", "Koltuk", 100, "1/9"]), &json!("w1")));
        assert_eq!(["2027-01", "2027-02", "2028-02", "2027-04"].map(last_day), [31, 28, 29, 30]);
        k(&["-add", "2028-01-05 | Ev | Tarihli | 1", "Ev | Günlü | 2", "-d", "8"]).unwrap();
        assert_eq!((&g(2)["g"][0], &g(3)["g"][0]), (&json!("2028-01-05"), &json!("2027-03-08")));
        assert!(k(&["-add"]).unwrap().contains("2 gider, ₺3. Eklendi.")); // from standard input
        assert!(k(&["-add", "Market | Süt | 45.90"]).unwrap().contains("DİKKAT"));
        for bad in [&["-add", "Ev | a | 5", "Ev | b | x"][..], &["-add", "Ev | a"], &["-add", "Ev | a | 5", "-m", "2", "-d", "30"]] {
            assert!(k(bad).unwrap_err().starts_with("Hiçbiri eklenmedi."), "{bad:?}");
        }
        assert_eq!(commands::read(&f.0).unwrap().len(), 7);
        // Rows that the app has not taken in yet are in the list too: 02 Önce, 08 Günlü, 15 Süt …
        let l = k(&["-l"]).unwrap();
        assert!(l.contains("2  *  08 Mar  Ev      Günlü") && l.contains("7 gider"), "{l}");
        k(&["-edit", "2", "Ev | Yeni | 3"]).unwrap();
        assert_eq!(g(3)["g"], json!(["2027-03-08", "Ev", "Yeni", 3]));
        k(&["-edit", "2", "Ev | Yeni | 3", "-d", "9"]).unwrap();
        assert_eq!(g(3)["g"][0], "2027-03-09");
        assert!(k(&["-rm", "1"]).unwrap_err().contains("uygulamadan değiştir")); // typed in the app
        assert!(k(&["-rm", "2"]).unwrap_err().contains("-yes") && !g(3)["g"].is_null()); // nobody to ask
        assert_eq!(go(&f, Some("h"), &["-rm", "2"]).unwrap(), "Silinmedi.");
        assert_eq!(go(&f, Some("e"), &["-rm", "2"]).unwrap(), "Silindi.");
        assert!(g(3)["g"].is_null() && k(&["-l"]).unwrap().contains("6 gider") && k(&["-rm", "99", "-yes"]).is_err());
        assert!(k(&["-rm", "1", "-yes", "-w", "bebek", "-m", "4"]).unwrap().contains("Koltuk") && g(1)["g"].is_null());
    }

    #[test]
    fn check_and_undo() {
        let f = folder("try", "tr");
        let k = |a: &[&str]| go(&f, None, a);
        let count = || commands::read(&f.0).unwrap().iter().filter(|k| !k["g"].is_null()).count();
        // Same name, same day or same installment with the same amount; another amount or month is a new one
        let c = k(&["-add", "-try", "2027-03 | Ev | SONRA | 1500.50", "2027-03-02 | Ev | Baska ad | 5", "2027-03-09 | Ev | Diğer | 5 | 1/2", "2027-03 | Ev | Sonra | 1500", "2027-05 | Ev | Sonra | 1500.50"]).unwrap();
        assert_eq!(c.matches("DİKKAT").count(), 3, "{c}");
        assert!(c.contains("zaten var: 20.03.2027 Sonra") && c.ends_with("5 gider, ₺4.511. 3 tanesi tabloda zaten var gibi. Yalnızca deneme, hiçbir şey eklenmedi."), "{c}");
        assert_eq!(count(), 0);
        let e = k(&["-add", "-try", "2027-03 | Ev | a | x", "2027-03 | Ev | b | 1", "2026-12-30 | Ev | c | 1"]).unwrap_err();
        assert!(e.contains("satır 1:") && !e.contains("satır 2:") && e.contains("satır 3:"), "{e}");
        assert!(k(&["-undo", "-yes"]).is_err());
        k(&["-add", "Ev | Eski | 1"]).unwrap();
        k(&["-add", "2027-03 | Ev | Bir | 1", "2027-04 | Ev | İki | 2", "-w", "bebek"]).unwrap();
        assert!(k(&["-undo"]).unwrap_err().contains("2 gider. Geri almak için") && go(&f, Some("h"), &["-undo"]).is_ok() && count() == 3);
        let c = k(&["-undo", "-yes"]).unwrap();
        assert!(c.starts_with("Bebek · Mart 2027") && c.contains("Bebek · Nisan 2027") && c.ends_with("2 gider geri alındı.") && !c.contains("Eski"), "{c}");
        // A second one does not go on to the addition before it
        assert!(k(&["-undo", "-yes"]).is_err() && count() == 1);
        assert!(k(&["-l", "-try"]).is_err() && k(&["-undo", "-w", "bebek"]).is_err());
    }

    #[test]
    fn currencies_stay_apart() {
        let f = folder("currency", "tr");
        let k = |arg: &[&str]| go(&f, None, arg);
        let c = k(&["-add", "Abonelik | Bulut | 9,99 USD", "Ev | Süt | 5", "Ev | Otel | €100 | 1/2"]).unwrap();
        assert!(c.contains("$9,99") && c.contains("€100") && c.ends_with("3 gider, ₺5 + $9,99 + €100. Eklendi."), "{c}");
        let s = k(&["-s"]).unwrap();
        assert!(s.contains("5 gider, ₺1.510,50 + $9,99 + €100") && s.contains("Ev") && s.contains("$9,99\n"), "{s}");
        assert!(k(&["-add", "-try", "Ev | Süt | 5 usd"]).unwrap().ends_with("1 gider, $5. Yalnızca deneme, hiçbir şey eklenmedi."));
        assert!(k(&["-add", "Ev | a | 5 elma"]).unwrap_err().contains("para birimi tanınmadı"));
        k(&["-edit", "2", "Abonelik | Bulut | 12"]).unwrap();
        assert!(k(&["-l"]).unwrap().contains("$12"), "{}", k(&["-l"]).unwrap()); // the currency stays unless a new one is written
    }

    #[test]
    fn guide_for_ai() {
        let (tr, en) = (folder("ai-tr", "tr"), folder("ai-en", "en"));
        let c = go(&tr, None, &["-ai"]).unwrap();
        assert!(c.contains("- Today: 2027-03-15\n- App language: Turkish") && c.ends_with("- Wallets: Kendim, Bebek\n- Categories: Ev"), "{c}");
        assert!(go(&en, None, &["--ai"]).unwrap().contains("- Wallets: Me, Baby"));
        assert!([HELP_TR, HELP_EN].iter().all(|h| h.lines().nth(2).unwrap().ends_with("cuzdone -ai")));
        assert!(c.contains("## What counts as an expense") && c.contains("Never guess") && !c.contains("{RULES}"));
        // The rows of the guide itself are right
        let rows: Vec<_> = c.lines().map(str::trim).filter(|l| l.starts_with("2027-")).collect();
        assert_eq!(rows.len(), 2);
        assert!(go(&tr, None, &[&["-add", "-try"], &rows[..]].concat()).is_ok());
    }

    #[test]
    fn carried_installments_can_be_hidden() {
        let f = folder("installments", "tr");
        let k = |a: &[&str]| go(&f, None, a);
        k(&["-add", "2027-04-09 | Ev | Yeni | 7"]).unwrap();
        assert!(k(&["-s", "-m", "4"]).unwrap().contains("2 gider, ₺12") && k(&["-i"]).unwrap().contains("gösteriliyor"));
        // For one command; the numbers of the list do not move
        let l = k(&["-l", "-m", "4", "-i", "off"]).unwrap();
        assert!(l.contains("2  *  09 Nis") && !l.contains("Önce ") && l.contains("1 gider, ₺7\n") && l.contains("gelen 1 taksit (₺5) gizli"), "{l}");
        assert!(k(&["-l", "-m", "4"]).unwrap().contains("2 gider, ₺12"));
        // By itself it stays
        assert!(k(&["-i", "off"]).unwrap().contains("gizli") && k(&["-i"]).unwrap().contains("gizli"));
        assert!(k(&["-s", "-m", "4"]).unwrap().contains("1 gider, ₺7") && k(&["-s", "-m", "4", "-i", "on"]).unwrap().contains("2 gider, ₺12"));
        assert!(k(&["-s", "-all", "-m", "4"]).unwrap().contains("1 gider, ₺7") && k(&["-l", "-m", "3"]).unwrap().contains("1/2")); // 1/2 started there
        k(&["-i", "on"]).unwrap();
        assert!(k(&["-s", "-m", "4"]).unwrap().contains("2 gider, ₺12"));
        assert!(k(&["-i", "x"]).is_err() && k(&["-add", "Ev | a | 1", "-i", "off"]).is_err() && k(&["-s", "-i"]).is_err());
    }
}
