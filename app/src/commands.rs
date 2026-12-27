//! Command line: rows are written to added.json and the table (data.json) picks them up itself.
//! So rows can be added while the app is open or closed, and the two never write the same file.
//! added.json: [{"id": "g…", "g": ["2027-01-08", "Fatura", "Elektrik", 950, "3/12", "TRY"], "w": "wallet id"}], "g": null when deleted,
//! no "w" for the main wallet. The installment is "" if there is only a currency. Rows from older versions have no currency.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use serde_json::{Value, json};

use crate::storage::{self, timestamp, replace_file};

pub const FILE: &str = "added.json";
const HIDE: &str = "--installments-hide";
pub const FIRST_MONTH: &str = "2027-01"; // same as in index.html
const HELP: &str = "\
cuzdone                    open the window
cuzdone --no-password      open it without asking for the password (if you forgot it)
cuzdone add [ROW...]       ROW: \"2027-01-08 | Bills | Electricity | 74 | 3/12\" (day and installment are optional)
                           write \"monthly\" instead of the installment to repeat it every month
                           9.99 USD is in dollars, without a code the default currency of the app is used
                           without a ROW it reads standard input; if one row is wrong, none is added
cuzdone list [MONTH]       rows added this way, with their ids and state
cuzdone edit ID ROW        change one
cuzdone remove ID          delete one
cuzdone summary [MONTH]    totals by month and category, including rows typed in the window
                           --installments-hide leaves out installments that came from earlier months
                           --all shows every wallet and their total
cuzdone wallets [MONTH]    the wallets with their totals of the month (this month if none is given)

--wallet NAME              after add, list or summary: that wallet instead of the main one, e.g. --wallet Baby

Türkçe: ekle, liste, duzelt, sil, ozet, cuzdanlar, --cuzdan AD, --hepsi, \"her ay\"";

/// The commands of this file, everything else is in cli.rs
pub const WORDS: &[&str] = &["add", "ekle", "list", "liste", "edit", "duzelt", "remove", "sil", "summary", "ozet", "wallets", "cuzdanlar"];

/// Names of the ready wallets, same as PEOPLE in index.html
const READY: &[(&str, &str, &str)] = &[
    ("self", "Kendim", "Me"),
    ("baby", "Bebek", "Baby"),
    ("wife", "Eşim", "Wife"),
    ("husband", "Eşim", "Husband"),
    ("daughter", "Kızım", "Daughter"),
    ("son", "Oğlum", "Son"),
    ("mother", "Annem", "Mom"),
    ("father", "Babam", "Dad"),
    ("sister", "Kız kardeşim", "Sister"),
    ("brother", "Erkek kardeşim", "Brother"),
    ("grandfather", "Dede", "Grandpa"),
    ("grandmother", "Babaanne", "Grandma"),
    ("nana", "Anneanne", "Nana"),
    ("home", "Ev", "Home"),
    ("car", "Araba", "Car"),
    ("holiday", "Tatil", "Holiday"),
    ("renovation", "Tadilat", "Renovation"),
    ("pet", "Evcil hayvan", "Pet"),
    ("work", "İş", "Work"),
    ("school", "Okul", "School"),
    ("wedding", "Düğün", "Wedding"),
    ("money", "Diğer", "Other"),
];

/// The currencies and their symbols, same as CURRENCIES in index.html
pub const CURRENCIES: &[(&str, &str)] = &[
    ("TRY", "₺"), ("USD", "$"), ("EUR", "€"), ("GBP", "£"), ("CHF", "CHF"), ("AZN", "₼"), ("GEL", "₾"), ("RUB", "₽"), ("UAH", "₴"), ("KZT", "₸"),
    ("AED", "AED"), ("SAR", "SAR"), ("QAR", "QAR"), ("KWD", "KWD"), ("BGN", "BGN"), ("RON", "RON"), ("PLN", "zł"), ("CZK", "Kč"), ("SEK", "SEK"), ("NOK", "NOK"),
    ("DKK", "DKK"), ("JPY", "¥"), ("CNY", "CN¥"), ("KRW", "₩"), ("INR", "₹"), ("CAD", "CA$"), ("AUD", "A$"), ("BRL", "R$"),
];

fn known_currency(s: &str) -> Option<&'static str> {
    let s = s.trim().to_uppercase();
    CURRENCIES.iter().find(|(code, symbol)| *code == s || symbol.to_uppercase() == s || *code == "TRY" && s == "TL").map(|c| c.0)
}

/// "9.99 USD", "$9.99" -> ("9.99", Some("USD")). None if what stands beside the number is not a currency.
fn split_currency(s: &str) -> Option<(&str, Option<&'static str>)> {
    let s = s.trim();
    let part = |c: char| c.is_ascii_digit() || c == '.' || c == ',';
    let (Some(start), Some(end)) = (s.find(part), s.rfind(part)) else {
        return if s.is_empty() { Some(("", None)) } else { known_currency(s).map(|c| ("", Some(c))) };
    };
    let (before, after) = (s[..start].trim(), s[end + 1..].trim());
    let currency = match (before.is_empty(), after.is_empty()) {
        (true, true) => None,
        (false, true) => Some(known_currency(before)?),
        (true, false) => Some(known_currency(after)?),
        _ => Some(known_currency(before).filter(|c| known_currency(after) == Some(c))?),
    };
    Some((&s[start..=end], currency))
}

/// The default currency chosen in the app. None before its first start.
fn chosen_currency(dir: &Path) -> Option<&'static str> {
    let data: Value = fs::read_to_string(dir.join("data.json")).ok().and_then(|m| serde_json::from_str(&m).ok())?;
    CURRENCIES.iter().find(|c| data["aylik_gider_para"] == c.0).map(|c| c.0)
}

pub fn default_currency(dir: &Path) -> &'static str {
    chosen_currency(dir).unwrap_or("TRY")
}

/// Cents of each currency. They are never added together.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Sum(BTreeMap<String, i64>);

impl Sum {
    pub fn add(&mut self, currency: &str, cents: i64) {
        *self.0.entry(currency.into()).or_default() += cents;
    }
    pub fn join(&mut self, other: &Sum) {
        other.0.iter().for_each(|(c, n)| self.add(c, *n));
    }
    pub fn of<'a>(all: impl IntoIterator<Item = &'a Sum>) -> Sum {
        all.into_iter().fold(Sum::default(), |mut t, s| {
            t.join(s);
            t
        })
    }
    /// Amounts in the order they are shown: the default currency first
    pub fn ranked(&self, first: &str) -> Vec<i64> {
        let of = |c: &str| self.0.get(c).copied().unwrap_or(0);
        std::iter::once(of(first)).chain(CURRENCIES.iter().map(|c| of(c.0))).collect()
    }
    /// "₺1.500 + $20"
    pub fn text(&self, first: &str) -> String {
        let order = std::iter::once(first).chain(CURRENCIES.iter().map(|c| c.0).filter(|c| *c != first));
        let l: Vec<_> = order.filter_map(|c| self.0.get(c).filter(|n| **n != 0).map(|n| format_amount(*n, c))).collect();
        if l.is_empty() { format_amount(0, first) } else { l.join(" + ") }
    }
}

/// An English command also gets English output.
const ENGLISH: &[(&str, &str)] = &[
    ("Böyle bir gider yok, `liste` ile bak.", "No such expense, see `cuzdone list`."), ("Bu gider uygulamada elle değiştirilmiş, oradan düzeltilmeli.", "This expense was changed by hand in the app, correct it there."),
    ("Böyle bir cüzdan yok: ", "No such wallet: "), ("Bu adda birden çok cüzdan var: ", "More than one wallet has this name: "), ("Olanlar: ", "The wallets are: "), ("Kimliğiyle yaz: ", "Use the id: "),
    ("Cüzdan: ", "Wallet: "), ("Bütün cüzdanlar", "All wallets"), (" (ana)", " (main)"),
    ("NOT: Önceki aylardan gelen ", "NOTE: Includes "), (" taksit (", " installment(s) from earlier months ("), (") toplama dahil. Onlar olmadan görmek için sonuna ", "). To leave them out, add "), (" ekle.", " at the end."),
    ("Önceki aylardan gelen taksitler dahil değil: ", "Installments from earlier months are left out: "),
    ("Hiçbiri eklenmedi. ", "Nothing was added. Row "), (". satır: ", ": "), (" gider eklendi.", " added."), ("Eklenecek satır yok.", "No rows to add."),
    ("DİKKAT: aynısı önceden de vardı", "NOTE: the same row was already there"), ("DİKKAT: ", "NOTE: "), (" giderin tutarı okunamadı", " amounts could not be read"),
    (" gider henüz tabloda değil, uygulama açılınca işlenecek.", " not in the table yet, they will be added when the app is opened."),
    ("uygulama açılınca işlenecek", "will be added when the app is opened"), ("geri dönüşüm kutusunda", "in the recycle bin"), ("elle değiştirilmiş", "changed by hand"),
    ("tabloda", "in the table"), ("-> silindi", "-> removed"), ("Kategorisiz", "Uncategorized"), ("Kayıt yok.", "No records."),
    ("tarih | kategori | gider | tutar | taksit bekleniyor", "expected: date | category | expense | amount | installment"),
    ("tarih geçersiz", "invalid date"), ("kategori ya da gider adı boş", "category or expense name is empty"), ("tutar geçersiz", "invalid amount"), ("para birimi tanınmadı", "unknown currency"), (", 9.99 USD gibi yazılır", ", write it like 9.99 USD"),
    (", 1299.90 gibi yazılır", ", write it like 1299.90"), ("tutar 0 olamaz", "the amount cannot be 0"), ("taksit geçersiz", "invalid installment"),
    (", 3/12 ya da \"her ay\" yazılır", ", write 3/12 or \"monthly\""), ("kayıtlar 2027-01 ayında başlar", "records start in 2027-01"),
    (" okunamadı", " could not be read"), (" bozuk", " is damaged"), ("yazılamadı", "could not write"), (" gider, ", " expense(s), "), ("her ay", "monthly"),
];

/// Reads the added rows. A damaged file is an error and is not overwritten.
pub fn read(dir: &Path) -> Result<Vec<Value>, String> {
    let text = match fs::read_to_string(dir.join(FILE)) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("{FILE} okunamadı: {e}")),
    };
    let l: Vec<Value> = serde_json::from_str(&text).map_err(|e| format!("{FILE} bozuk: {e}"))?;
    let valid = |k: &Value| k["id"].as_str().is_some_and(|i| i.starts_with('g')) && (k["w"].is_null() || k["w"].is_string()) && (k["g"].is_null() || parse_row(&row_text(&k["g"])).is_ok_and(|g| g == k["g"]));
    match l.iter().position(|k| !valid(k)) {
        Some(i) => Err(format!("{FILE} bozuk: {}. kayıt geçersiz", i + 1)),
        None => Ok(l),
    }
}

pub fn translate(m: String) -> String {
    ENGLISH.iter().fold(m, |m, (tr, en)| m.replace(tr, en))
}

/// Whether the app is in English. Before its first start: yes.
pub fn english(dir: &Path) -> bool {
    let data: Value = fs::read_to_string(dir.join("data.json")).ok().and_then(|m| serde_json::from_str(&m).ok()).unwrap_or_default();
    data["aylik_gider_dil"] != "tr"
}

pub fn run(dir: &Path, arg: &[String]) -> Result<String, String> {
    // --wallet NAME, --wallet=NAME and --all can be anywhere
    let (mut rest, mut choice, mut all) = (Vec::<&str>::new(), None, false);
    let mut words = arg.iter().map(String::as_str);
    while let Some(a) = words.next() {
        match a.split_once('=') {
            _ if a == "--wallet" || a == "--cuzdan" => choice = Some(words.next().ok_or(HELP)?),
            Some(("--wallet" | "--cuzdan", name)) => choice = Some(name),
            _ if a == "--all" || a == "--hepsi" => all = true,
            _ => rest.push(a),
        }
    }
    let tr = rest.first().and_then(|a| match *a {
        "add" => Some("ekle"),
        "list" => Some("liste"),
        "edit" => Some("duzelt"),
        "remove" => Some("sil"),
        "summary" => Some("ozet"),
        "wallets" => Some("cuzdanlar"),
        _ => None,
    });
    if let Some(tr) = tr {
        rest[0] = tr;
        return execute(dir, &rest, choice, all).map(translate).map_err(translate);
    }
    execute(dir, &rest, choice, all)
}

fn execute(dir: &Path, arg: &[&str], choice: Option<&str>, all: bool) -> Result<String, String> {
    let fits = match arg.first() {
        Some(&"ozet") => !(all && choice.is_some()),
        Some(&("ekle" | "liste")) => !all,
        _ => !all && choice.is_none(),
    };
    if !fits {
        return Err(HELP.into());
    }
    match arg[..] {
        ["ekle", ref rows @ ..] => {
            // A wrong wallet name must not wait for the rows
            let wallet = choice.map(|c| find(&wallets(dir)?, c).cloned()).transpose()?;
            let mut text = rows.join("\n");
            if rows.is_empty() {
                io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
            }
            add(dir, &text, wallet.as_ref())
        }
        ["liste"] => list(dir, "", choice),
        ["liste", month] => list(dir, month, choice),
        ["duzelt", id, s] => {
            let g = parse_row(s)?;
            change(dir, id, g)
        }
        ["sil", id] => change(dir, id, Value::Null),
        ["ozet", ref rest @ ..] => {
            let months: Vec<_> = rest.iter().filter(|a| **a != HIDE).collect();
            let hide = rest.len() > months.len();
            let month = match months[..] {
                [] => "",
                [month] if !month.starts_with('-') => month,
                _ => return Err(HELP.into()),
            };
            summary(dir, month, hide, choice, all)
        }
        ["cuzdanlar"] => {
            let now = timestamp();
            overview(dir, std::cmp::max(&now[..7], FIRST_MONTH))
        }
        ["cuzdanlar", month] if storage::is_month(month) => overview(dir, month),
        _ => Err(HELP.into()),
    }
}

#[derive(Clone)]
pub struct Wallet {
    pub id: String,
    /// As it is seen in the app
    pub name: String,
    /// The Turkish and English names of a ready wallet that was not renamed
    ready: Option<(&'static str, &'static str)>,
    main: bool,
    /// aylar, alinan, cop, like the main record. Every row has its currency (para)
    pub data: Value,
    /// The default currency of the app
    pub currency: &'static str,
}

/// The wallets in the order of the app. Before the first start there is only an empty main one.
pub fn wallets(dir: &Path) -> Result<Vec<Wallet>, String> {
    let mut root = match fs::read_to_string(dir.join("data.json")) {
        Ok(m) if storage::check(&m).is_ok() => serde_json::from_str::<Value>(&m).unwrap(),
        Ok(_) => return Err("data.json bozuk, uygulamayı açıp yedekten dön.".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
        Err(e) => return Err(format!("data.json okunamadı: {e}")),
    };
    let currency = CURRENCIES.iter().find(|c| root["aylik_gider_para"] == c.0).map_or("TRY", |c| c.0);
    let (english, mut main) = (root["aylik_gider_dil"] == "en", root["aylik_gider"].take());
    let list = match root["aylik_gider_cuzdanlar"].take() {
        Value::Array(l) => l,
        _ => vec![json!({"id": "main", "name": "", "who": "self"})],
    };
    Ok(list
        .into_iter()
        .map(|mut w| {
            let typed = w["name"].as_str().unwrap_or("").to_string();
            let ready = READY.iter().find(|r| typed.is_empty() && w["who"] == r.0).map(|r| (r.1, r.2));
            let is_main = w["data"].is_null();
            let mut data = if is_main { main.take() } else { w["data"].take() };
            // Rows from before currencies: the page gives them the default one too
            for v in data["aylar"].as_object_mut().into_iter().flatten().filter_map(|(_, l)| l.as_array_mut()).flatten().filter(|v| v.is_object()) {
                if !CURRENCIES.iter().any(|c| v["para"] == c.0) {
                    v["para"] = json!(currency);
                }
            }
            Wallet {
                id: w["id"].as_str().unwrap_or("").into(),
                name: ready.map_or(typed, |(tr, en)| if english { en } else { tr }.into()),
                ready,
                main: is_main,
                data,
                currency,
            }
        })
        .collect())
}

pub fn lower(s: &str) -> String {
    s.trim().replace('I', "ı").replace('İ', "i").to_lowercase()
}

/// A wallet by its name, a ready one in either language, or by its id
pub fn find<'a>(all: &'a [Wallet], name: &str) -> Result<&'a Wallet, String> {
    // "BABY" is written with a dotless I in Turkish capitals, so both ways count
    let same = |s: &str| lower(s) == lower(name) || s.trim().to_lowercase() == name.trim().to_lowercase();
    let found: Vec<_> = all.iter().filter(|w| w.id == name || same(&w.name) || w.ready.is_some_and(|(tr, en)| same(tr) || same(en))).collect();
    let names = |l: &[&Wallet], id: bool| l.iter().map(|w| if id { format!("{} = {}", w.id, w.name) } else { w.name.clone() }).collect::<Vec<_>>().join(", ");
    match found[..] {
        [w] => Ok(w),
        [] => Err(format!("Böyle bir cüzdan yok: {name}\nOlanlar: {}", names(&all.iter().collect::<Vec<_>>(), false))),
        _ => Err(format!("Bu adda birden çok cüzdan var: {name}\nKimliğiyle yaz: {}", names(&found, true))),
    }
}

pub fn chosen<'a>(all: &'a [Wallet], choice: Option<&str>) -> Result<&'a Wallet, String> {
    choice.map_or_else(|| all.iter().find(|w| w.main).ok_or_else(|| "data.json bozuk".to_string()), |c| find(all, c))
}

/// Whether an added row belongs to a wallet
fn belongs(k: &Value, w: &Wallet) -> bool {
    k["w"].as_str().map_or(w.main, |id| id == w.id)
}

/// Two commands at the same time must not overwrite each other
fn lock(dir: &Path) -> Result<File, String> {
    let f = File::create(dir.join(".added.lock")).map_err(|e| e.to_string())?;
    f.lock().map_err(|e| e.to_string())?;
    Ok(f)
}

fn write(dir: &Path, l: &[Value]) -> Result<(), String> {
    let rows: Vec<_> = l.iter().map(Value::to_string).collect();
    replace_file(&dir.join(FILE), &format!("[\n{}\n]\n", rows.join(",\n"))).map_err(|e| format!("yazılamadı: {e}"))
}

fn add(dir: &Path, text: &str, wallet: Option<&Wallet>) -> Result<String, String> {
    let mut new = vec![];
    for (i, s) in text.lines().enumerate().filter(|(_, s)| !s.trim().is_empty()) {
        new.push(parse_row(s).map_err(|e| format!("Hiçbiri eklenmedi. {}. satır: {e}: {s}", i + 1))?);
    }
    if new.is_empty() {
        return Err("Eklenecek satır yok.".into());
    }
    let count = new.len();
    let same = insert(dir, new, wallet)?;
    let mut output = String::new();
    for (k, same) in read(dir)?.iter().rev().take(count).rev().zip(same) {
        output += &format!("{} | {}{}\n", k["id"].as_str().unwrap(), row_text(&k["g"]), if same { "   DİKKAT: aynısı önceden de vardı" } else { "" });
    }
    let place = wallet.map_or(String::new(), |w| format!(" Cüzdan: {}", w.name));
    Ok(format!("{output}{count} gider eklendi.{place}"))
}

/// Adds the rows to a wallet, the main one if none is given. Tells for each whether the same one was already there.
pub fn insert(dir: &Path, new: Vec<Value>, wallet: Option<&Wallet>) -> Result<Vec<bool>, String> {
    let _lock = lock(dir)?;
    let mut l = read(dir)?;
    // The currency is kept with the row, so that a new default one does not change it
    let chosen = chosen_currency(dir);
    let new: Vec<_> = new.into_iter().map(|g| with_currency(g, chosen)).collect();
    // Rows added in the same millisecond must not get the same id
    let stamp = loop {
        let z = timestamp();
        if !l.iter().any(|k| k["id"].as_str().is_some_and(|i| i.starts_with(&format!("g{z}-")))) {
            break z;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    let home = wallet.filter(|w| !w.main).map_or(Value::Null, |w| json!(w.id));
    let same = new.iter().map(|g| l.iter().any(|k| with_currency(k["g"].clone(), chosen) == *g && k["w"] == home)).collect();
    for (i, g) in new.into_iter().enumerate() {
        let id = format!("g{stamp}-{i}");
        l.push(if home.is_null() { json!({"id": id, "g": g}) } else { json!({"id": id, "g": g, "w": home}) });
    }
    write(dir, &l)?;
    Ok(same)
}

/// Completes a row that has no currency of its own
fn with_currency(mut g: Value, currency: Option<&str>) -> Value {
    if let (Some(c), Some(a)) = (currency, g.as_array_mut().filter(|a| a.len() < 6)) {
        a.resize(5, json!(""));
        a.push(json!(c));
    }
    g
}

pub fn change(dir: &Path, id: &str, g: Value) -> Result<String, String> {
    let _lock = lock(dir)?;
    let mut l = read(dir)?;
    let all = wallets(dir)?;
    let k = l.iter_mut().find(|k| k["id"] == id && !k["g"].is_null()).ok_or("Böyle bir gider yok, `liste` ile bak.")?;
    if all.iter().find(|w| belongs(k, w)).is_some_and(|w| place(&w.data, k) == Place::Edited) {
        return Err("Bu gider uygulamada elle değiştirilmiş, oradan düzeltilmeli.".into());
    }
    // Without a currency in the new row it stays in its old one
    let shown = all.iter().filter_map(|w| w.data["aylar"].as_object()).flatten().filter_map(|(_, l)| l.as_array()).flatten().find(|v| v["id"] == id);
    let old = k["g"][5].as_str().or_else(|| shown.and_then(|v| v["para"].as_str())).map(str::to_string);
    let g = with_currency(g, old.as_deref().or(chosen_currency(dir)));
    let output = format!("{} -> {}", row_text(&k["g"]), if g.is_null() { "silindi".into() } else { row_text(&g) });
    k["g"] = g;
    write(dir, &l)?;
    Ok(output)
}

/// Removes several added rows at once
pub fn remove_all(dir: &Path, ids: &[String]) -> Result<(), String> {
    let _lock = lock(dir)?;
    let mut l = read(dir)?;
    l.iter_mut().filter(|k| k["id"].as_str().is_some_and(|i| ids.iter().any(|x| x == i))).for_each(|k| k["g"] = Value::Null);
    write(dir, &l)
}

fn list(dir: &Path, month: &str, choice: Option<&str>) -> Result<String, String> {
    let (l, all) = (read(dir)?, wallets(dir)?);
    let w = chosen(&all, choice)?;
    let l: Vec<_> = l.iter().filter(|k| belongs(k, w) && k["g"][0].as_str().is_some_and(|t| t.starts_with(month))).collect();
    let (mut c, mut sum) = (String::new(), Sum::default());
    for k in &l {
        sum.add(k["g"][5].as_str().unwrap_or(w.currency), cents(&k["g"][3]));
        let y = match place(&w.data, k) {
            Place::InTable => "tabloda",
            Place::Waiting => "uygulama açılınca işlenecek",
            Place::InBin => "geri dönüşüm kutusunda",
            Place::Edited => "elle değiştirilmiş",
        };
        c += &format!("{} | {} | {y}\n", k["id"].as_str().unwrap(), row_text(&k["g"]));
    }
    Ok(format!("{c}{} gider, {}", l.len(), sum.text(w.currency)))
}

/// Whether an installment came from the month before (2/11 after 1/11), with the same rules as sourceOf in the page.
pub fn is_carried(months: &Value, month: &str, v: &Value) -> bool {
    let installment = |v: &Value| -> Option<(u32, u32)> {
        let (no, count) = v["taksit"].as_str()?.split_once('/')?;
        let (no, count) = (no.trim().parse().ok()?, count.trim().parse().ok()?);
        (1..=count).contains(&no).then_some((no, count))
    };
    let name = |v: &Value| lower(v["isim"].as_str().unwrap_or(""));
    let Some((no, count)) = installment(v).filter(|t| t.0 > 1) else { return false };
    let Some((Ok(y), Ok(m))) = month.split_once('-').map(|(y, m)| (y.parse::<u32>(), m.parse::<u32>())) else { return false };
    let before = if m > 1 { format!("{y}-{:02}", m - 1) } else { format!("{}-12", y - 1) };
    months[&before].as_array().into_iter().flatten().any(|x| {
        installment(x) == Some((no - 1, count))
            && x["para"] == v["para"]
            && match (x["seri"].as_str(), v["seri"].as_str()) {
                (Some(a), Some(b)) => a == b,
                _ => !name(v).is_empty() && name(x) == name(v),
            }
    })
}

/// Installments that came from earlier months
#[derive(Default)]
pub struct Carried {
    pub count: usize,
    pub sum: Sum,
}

pub struct Month<'a> {
    pub count: usize,
    pub categories: BTreeMap<&'a str, Sum>,
    pub unread: usize,
}

impl Month<'_> {
    pub fn sum(&self) -> Sum {
        Sum::of(self.categories.values())
    }
}

pub fn months<'a>(table: &'a Value, month: &str, hide: bool, carried: &mut Carried) -> Vec<(&'a str, Month<'a>)> {
    let mut all = vec![];
    for (a, l) in table["aylar"].as_object().into_iter().flatten().filter(|(a, _)| a.starts_with(month)) {
        let mut m = Month { count: 0, categories: BTreeMap::new(), unread: 0 };
        for v in l.as_array().into_iter().flatten() {
            let amount = parse_amount(v["tutar"].as_str().unwrap_or(""));
            let currency = v["para"].as_str().unwrap_or("TRY");
            if is_carried(&table["aylar"], a, v) {
                carried.count += 1;
                carried.sum.add(currency, amount.unwrap_or(0));
                if hide {
                    continue;
                }
            }
            m.count += 1;
            match amount {
                Some(n) => m.categories.entry(v["kategori"].as_str().filter(|k| !k.is_empty()).unwrap_or("Kategorisiz")).or_default().add(currency, n),
                None => m.unread += 1,
            }
        }
        if m.count > 0 {
            all.push((a.as_str(), m));
        }
    }
    all
}

/// How many expenses a period has and their total
pub fn totals(table: &Value, period: &str, hide: bool, carried: &mut Carried) -> (usize, Sum) {
    months(table, period, hide, carried).iter().fold((0, Sum::default()), |mut t, (_, m)| {
        t.0 += m.count;
        t.1.join(&m.sum());
        t
    })
}

fn waiting(added: &[Value], w: &Wallet) -> usize {
    added.iter().filter(|k| !k["g"].is_null() && belongs(k, w) && place(&w.data, k) == Place::Waiting).count()
}

fn summary(dir: &Path, month: &str, hide: bool, choice: Option<&str>, all: bool) -> Result<String, String> {
    let (wallets, added) = (wallets(dir)?, read(dir)?);
    let shown: Vec<_> = if all { wallets.iter().collect() } else { vec![chosen(&wallets, choice)?] };
    let (mut c, mut carried, mut total) = (String::new(), Carried::default(), BTreeMap::<&str, (usize, Sum)>::new());
    let first = shown[0].currency;
    for w in &shown {
        let (months, waiting) = (months(&w.data, month, hide, &mut carried), waiting(&added, w));
        if (all || choice.is_some()) && (!months.is_empty() || waiting > 0) {
            c += &format!("{}Cüzdan: {}\n", if c.is_empty() { "" } else { "\n" }, w.name);
        }
        for (a, m) in months {
            let sum = m.sum();
            let t = total.entry(a).or_default();
            t.0 += m.count;
            t.1.join(&sum);
            c += &format!("{a}: {} gider, {}\n", m.count, sum.text(first));
            let mut categories: Vec<_> = m.categories.into_iter().collect();
            categories.sort_by_key(|(_, n)| std::cmp::Reverse(n.ranked(first)));
            categories.iter().for_each(|(k, n)| c += &format!("  {k}: {}\n", n.text(first)));
            if m.unread > 0 {
                c += &format!("  DİKKAT: {} giderin tutarı okunamadı\n", m.unread);
            }
        }
        if waiting > 0 {
            c += &format!("{waiting} gider henüz tabloda değil, uygulama açılınca işlenecek.\n");
        }
    }
    if all && !total.is_empty() {
        c += "\nBütün cüzdanlar\n";
        total.iter().for_each(|(a, (n, sum))| c += &format!("{a}: {n} gider, {}\n", sum.text(first)));
    }
    if carried.count > 0 {
        let (count, sum) = (carried.count, carried.sum.text(first));
        c += &if hide {
            format!("\nÖnceki aylardan gelen taksitler dahil değil: {count} gider, {sum}\n")
        } else {
            format!("\nNOT: Önceki aylardan gelen {count} taksit ({sum}) toplama dahil. Onlar olmadan görmek için sonuna {HIDE} ekle.\n")
        };
    }
    Ok(if c.is_empty() { "Kayıt yok.".into() } else { c.trim_end().into() })
}

/// Every wallet with its total of one month
fn overview(dir: &Path, month: &str) -> Result<String, String> {
    let (wallets, added) = (wallets(dir)?, read(dir)?);
    let (mut c, mut total) = (format!("{month}\n"), Sum::default());
    let width = wallets.iter().map(|w| w.name.chars().count()).max().unwrap_or(0);
    for w in &wallets {
        let (count, sum) = totals(&w.data, month, false, &mut Carried::default());
        total.join(&sum);
        c += &format!("{:width$} | {count} gider, {}{}\n", w.name, sum.text(w.currency), if w.main { " (ana)" } else { "" });
        let n = waiting(&added, w);
        if n > 0 {
            c += &format!("  {n} gider henüz tabloda değil, uygulama açılınca işlenecek.\n");
        }
    }
    Ok(format!("{c}Bütün cüzdanlar: {}", total.text(wallets.first().map_or("TRY", |w| w.currency))))
}

#[derive(PartialEq)]
pub enum Place {
    InTable,
    Waiting,
    InBin,
    Edited,
}

fn place(table: &Value, k: &Value) -> Place {
    let id = &k["id"];
    // alinan: which version of this row the page has taken in
    let taken = table["alinan"][id.as_str().unwrap()].as_str().and_then(|m| serde_json::from_str::<Value>(m).ok());
    if table["cop"].as_array().is_some_and(|c| c.iter().any(|c| &c["v"]["id"] == id)) {
        Place::InBin
    } else if taken.is_none() {
        Place::Waiting
    } else if !table["aylar"].as_object().into_iter().flatten().any(|(_, l)| l.as_array().unwrap().iter().any(|v| &v["id"] == id)) {
        Place::Edited
    } else if taken.as_ref() == Some(&k["g"]) {
        Place::InTable
    } else {
        Place::Waiting
    }
}

/// An added row the way the table keeps it. default: the currency of a row that has none
pub fn table_row(id: &str, g: &Value, default: &str) -> Value {
    let date: Vec<_> = g[0].as_str().unwrap_or("").split('-').collect();
    let amount = number(cents(&g[3]));
    json!({"id": id, "tarih": if let [y, m, d] = date[..] { format!("{d}.{m}.{y}") } else { String::new() }, "kategori": g[1], "isim": g[2], "tutar": amount, "taksit": g[4].as_str().unwrap_or(""), "para": g[5].as_str().unwrap_or(default)})
}

/// The table of a wallet with the rows that the app has not taken in yet, and how many those are
pub fn with_waiting(w: &Wallet, added: &[Value]) -> (Value, usize) {
    let mut table = w.data.clone();
    if !table["aylar"].is_object() {
        table = json!({"aylar": {}});
    }
    let months = table["aylar"].as_object_mut().unwrap();
    let mut count = 0;
    for k in added.iter().filter(|k| belongs(k, w) && place(&w.data, k) == Place::Waiting) {
        let before: usize = months.values().filter_map(Value::as_array).map(Vec::len).sum();
        months.values_mut().filter_map(Value::as_array_mut).for_each(|l| l.retain(|v| v["id"] != k["id"]));
        let after: usize = months.values().filter_map(Value::as_array).map(Vec::len).sum();
        if let Some(month) = k["g"][0].as_str() {
            months.entry(&month[..7]).or_insert_with(|| json!([])).as_array_mut().unwrap().push(table_row(k["id"].as_str().unwrap(), &k["g"], w.currency));
            count += 1;
        } else if after < before {
            count += 1;
        }
    }
    (table, count)
}

/// The added row behind a row of the table, if a command can change it
pub fn added_as<'a>(added: &'a [Value], w: &Wallet, v: &Value) -> Option<&'a Value> {
    added.iter().find(|k| v["id"].is_string() && k["id"] == v["id"] && !k["g"].is_null() && belongs(k, w))
}

/// "2027-01-08 | Fatura | Elektrik | 950 | 3/12" -> ["2027-01-08", "Fatura", "Elektrik", 950, "3/12"], "9.99 USD" adds "USD" at the end
pub fn parse_row(s: &str) -> Result<Value, String> {
    let a: Vec<_> = s.split('|').map(str::trim).collect();
    let (date, category, name, amount, installment) = match a[..] {
        [t, k, i, n] => (t, k, i, n, ""),
        [t, k, i, n, x] => (t, k, i, n, x),
        _ => return Err("tarih | kategori | gider | tutar | taksit bekleniyor".into()),
    };
    if !is_date(date) {
        return Err(format!("tarih geçersiz ({date})"));
    }
    if &date[..7] < FIRST_MONTH {
        return Err(format!("kayıtlar {FIRST_MONTH} ayında başlar"));
    }
    if category.is_empty() || name.is_empty() {
        return Err("kategori ya da gider adı boş".into());
    }
    if !amount.contains(|c: char| c.is_ascii_digit()) {
        return Err(format!("tutar geçersiz ({amount}), 1299.90 gibi yazılır"));
    }
    let Some((amount, currency)) = split_currency(amount) else {
        return Err(format!("para birimi tanınmadı ({amount}), 9.99 USD gibi yazılır"));
    };
    let is_number = |s: &str| !s.is_empty() && s.len() <= 10 && s.bytes().all(|b| b.is_ascii_digit());
    let (whole, fraction) = amount.split_once('.').unwrap_or((amount, "0"));
    if !is_number(whole) || !is_number(fraction) || fraction.len() > 2 {
        return Err(format!("tutar geçersiz ({amount}), 1299.90 gibi yazılır"));
    }
    let n: f64 = amount.parse().unwrap();
    if n == 0.0 {
        return Err("tutar 0 olamaz".into());
    }
    let mut g = json!([date, category, name, if n.fract() == 0.0 { json!(n as i64) } else { json!(n) }]);
    let installment = if installment.eq_ignore_ascii_case("monthly") { "her ay" } else { installment };
    if !installment.is_empty() {
        let valid = installment.split_once('/').is_some_and(|(k, t)| {
            is_number(k) && is_number(t) && k.len() <= 3 && t.len() <= 3 && (1..=t.parse::<u32>().unwrap()).contains(&k.parse().unwrap())
        });
        if !valid && installment != "her ay" {
            return Err(format!("taksit geçersiz ({installment}), 3/12 ya da \"her ay\" yazılır"));
        }
        g.as_array_mut().unwrap().push(json!(installment));
    }
    Ok(with_currency(g, currency))
}

fn row_text(g: &Value) -> String {
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let Some(a) = g.as_array() else { return String::new() };
    let mut parts: Vec<_> = a.iter().take(5).map(text).collect();
    if let (Some(c), Some(amount)) = (g[5].as_str(), parts.get_mut(3)) {
        *amount += &format!(" {c}");
    }
    parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" | ")
}

fn is_date(t: &str) -> bool {
    if !t.is_ascii() || !(t.len() == 7 || t.len() == 10 && t.as_bytes()[7] == b'-') || !storage::is_month(&t[..7]) {
        return false;
    }
    let (year, month): (u32, u32) = (t[..4].parse().unwrap(), t[5..7].parse().unwrap());
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    t.len() == 7 || t[8..].bytes().all(|b| b.is_ascii_digit()) && (1..=last).contains(&t[8..].parse().unwrap())
}

fn cents(v: &Value) -> i64 {
    (v.as_f64().unwrap_or(0.0) * 100.0).round() as i64
}

/// Turns an amount like "1.500,50" from the table into cents, with the same rules as the page.
pub fn parse_amount(s: &str) -> Option<i64> {
    let s: String = split_currency(s)?.0.chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return Some(0);
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (whole, fraction) = s.split_once(',').unwrap_or((&s, ""));
    let mut groups = whole.split('.');
    let first = groups.next()?;
    let grouped = whole.contains('.') && digits(first) && first.len() <= 3 && groups.all(|g| digits(g) && g.len() == 3);
    let plain = if grouped { format!("{}.{fraction}", whole.replace('.', "")) } else { s.replace(',', ".") };
    let (whole, fraction) = plain.split_once('.').unwrap_or((&plain, ""));
    let has_fraction = plain.contains('.') && !(grouped && !s.contains(','));
    if !digits(whole) || has_fraction && !(digits(fraction) && fraction.len() <= 2) {
        return None;
    }
    Some(whole.parse::<i64>().ok()? * 100 + format!("{fraction:0<2}").parse::<i64>().ok()?)
}

/// "1.500,50"
fn number(cents: i64) -> String {
    let whole = (cents / 100).to_string();
    let mut c = String::new();
    for (i, r) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            c.push('.');
        }
        c.push(r);
    }
    if cents % 100 != 0 {
        c += &format!(",{:02}", cents % 100);
    }
    c
}

/// "₺1.500,50", "CHF 20"
pub fn format_amount(cents: i64, currency: &str) -> String {
    let symbol = CURRENCIES.iter().find(|c| c.0 == currency).map_or(currency, |c| c.1);
    format!("{symbol}{}{}", if symbol.ends_with(char::is_alphabetic) { " " } else { "" }, number(cents))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rows() {
        assert_eq!(parse_row("2027-01-08 | Fatura | Elektrik | 950 | ").unwrap(), json!(["2027-01-08", "Fatura", "Elektrik", 950]));
        assert_eq!(parse_row("2028-02-29|Ev|Süt|129.99|3/12").unwrap(), json!(["2028-02-29", "Ev", "Süt", 129.99, "3/12"]));
        assert_eq!(parse_row("2027-01 | Ev | Süt | 5").unwrap(), json!(["2027-01", "Ev", "Süt", 5]));
        assert_eq!(parse_row("2027-01-05|Abonelik|Müzik|60|her ay").unwrap(), json!(["2027-01-05", "Abonelik", "Müzik", 60, "her ay"]));
        for k in [
            "", "a|b", "2026-12-31|Ev|a|5", "2027-02-29|Ev|a|5", "2027-13|Ev|a|5", "2027-01-0x|Ev|a|5", "2027-01-|Ev|a|5", "2027-01||a|5",
            "2027-01|Ev||5", "2027-01|Ev|a|", "2027-01|Ev|a|0", "2027-01|Ev|a|-5", "2027-01|Ev|a|1.500,5", "2027-01|Ev|a|1.500", "2027-01|Ev|a|5|13/12",
            "2027-01|Ev|a|5|0/3", "2027-01|Ev|a|5|x", "2027-01|Ev|a|5|1/2|z", "ğğ27-01|Ev|a|5",
        ] {
            assert!(parse_row(k).is_err(), "{k}");
        }
    }

    #[test]
    fn parses_and_formats_amounts() {
        for (s, n) in [("", 0), ("25.000", 2_500_000), ("1.500,50", 150_050), ("1500,5", 150_050), ("1500.50", 150_050), ("₺1.500 TL", 150_000), ("129,99", 12_999), ("7", 700), ("$59,99", 5_999), ("50 usd", 5_000), ("zł 5", 500)] {
            assert_eq!(parse_amount(s), Some(n), "{s}");
        }
        for s in ["abc", "1.50,0,1", "1,234", "-5", "5,", "1.500,", "5 elma", "$5 EUR"] {
            assert_eq!(parse_amount(s), None, "{s}");
        }
        assert_eq!((format_amount(8_028_999, "TRY"), format_amount(95_000, "TRY"), format_amount(0, "TRY"), format_amount(100_000_005, "TRY")), ("₺80.289,99".into(), "₺950".into(), "₺0".into(), "₺1.000.000,05".into()));
    }

    #[test]
    fn summary_can_leave_out_carried_installments() {
        let d = std::env::temp_dir().join(format!("cuzdone-summary-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let v = |name: &str, amount: &str, x: &str| json!({"kategori": "Ev", "isim": name, "tutar": amount, "taksit": x});
        let months = json!({"2027-01": [v("Telefon", "100", "2/11"), v("Su", "5", "")], "2027-02": [v("telefon", "100", "3/11"), v("Dolap", "40", "2/3"), v("Su", "7", "her ay")]});
        fs::write(d.join("data.json"), json!({"aylik_gider": {"aylar": months}}).to_string()).unwrap();
        let k = |a: &[&str]| run(&d, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let all = k(&["ozet", "2027-02"]).unwrap();
        assert!(all.starts_with("2027-02: 3 gider, ₺147") && all.contains("1 taksit (₺100)") && all.ends_with("--installments-hide ekle."), "{all}");
        for a in [["ozet", "2027-02", HIDE], ["ozet", HIDE, "2027-02"]] {
            let c = k(&a).unwrap();
            assert!(c.starts_with("2027-02: 2 gider, ₺47") && !c.contains("NOT:"), "{c}"); // 2/3 did not come from January, it stays
        }
        assert!(!k(&["ozet", "2027-01"]).unwrap().contains("taksit")); // nothing carried, no note
        assert!(k(&["summary", HIDE]).unwrap().contains("left out: 1 expense(s), ₺100"));
        assert!(k(&["summary"]).unwrap().contains("NOTE: Includes 1 installment(s) from earlier months (₺100). To leave them out, add --installments-hide at the end."));
        assert!(k(&["ozet", "--x"]).is_err());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn add_edit_remove() {
        let d = std::env::temp_dir().join(format!("cuzdone-commands-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let k = |a: &[&str]| run(&d, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(k(&["ekle", "2027-01|Ev|a|5", "2027-01|Ev|b|x"]).unwrap_err().contains("2. satır"));
        assert_eq!(read(&d).unwrap().len(), 0); // none if one is wrong
        k(&["ekle", "2027-01|Ev|a|5", "2027-02|Ev|b|6"]).unwrap();
        assert!(k(&["ekle", "2027-01|Ev|a|5"]).unwrap().contains("DİKKAT"));
        for _ in 0..50 {
            k(&["ekle", "2027-04|Ev|x|1"]).unwrap(); // rows added one after another get different ids
        }
        let mut l = read(&d).unwrap();
        assert_eq!(l.iter().map(|k| k["id"].as_str().unwrap()).collect::<std::collections::HashSet<_>>().len(), 53);
        l.truncate(3);
        write(&d, &l).unwrap();
        let id = |i: usize| read(&d).unwrap()[i]["id"].as_str().unwrap().to_string();
        k(&["duzelt", &id(0), "2027-01|Ev|a|7"]).unwrap();
        k(&["sil", &id(1)]).unwrap();
        assert!(k(&["sil", &id(1)]).is_err());
        assert!(k(&["liste"]).unwrap().ends_with("2 gider, ₺12"));
        // A row edited by hand in the table is not changed by a command
        let taken = json!({id(0): read(&d).unwrap()[0]["g"].to_string()});
        fs::write(d.join("data.json"), json!({"aylik_gider": {"aylar": {"2027-01": []}, "alinan": taken}}).to_string()).unwrap();
        assert!(k(&["duzelt", &id(0), "2027-01|Ev|a|8"]).is_err());
        k(&["ekle", "2027-03|Ev|c|9"]).unwrap();
        assert!(k(&["ozet"]).unwrap().contains("2 gider henüz tabloda değil"));
        fs::write(d.join("data.json"), r#"{"aylik_gider_para":"EUR","aylik_gider":{"aylar":{"2027-01":[{"kategori":"Ev","isim":"a","tutar":"1.500","taksit":""}]}}}"#).unwrap();
        assert!(k(&["ozet", "2027-01"]).unwrap().contains("€1.500"));
        // An English command also gets English output.
        let c = k(&["add", "2027-05|Home|Gym|39|monthly"]).unwrap();
        assert!(c.contains("| monthly") && c.ends_with("1 added."), "{c}");
        assert_eq!(read(&d).unwrap().last().unwrap()["g"][4], "her ay");
        assert!(k(&["add", "2027-05|Home|Gym|x"]).unwrap_err().starts_with("Nothing was added. Row 1: invalid amount"));
        assert!(k(&["list", "2027-05"]).unwrap().ends_with("1 expense(s), €39"));
        assert!(k(&["summary"]).unwrap().contains("not in the table yet"));
        // A damaged file is not overwritten
        fs::write(d.join(FILE), "[{").unwrap();
        assert!(k(&["ekle", "2027-01|Ev|a|5"]).is_err());
        assert_eq!(fs::read_to_string(d.join(FILE)).unwrap(), "[{");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn currencies_are_those_of_the_page() {
        let page = include_str!("../../index.html");
        let list = CURRENCIES.iter().map(|(code, symbol)| format!("{code}: \"{symbol}\"")).collect::<Vec<_>>().join(", ");
        assert!(page.contains(&format!("CURRENCIES = {{ {list} }};")));
    }

    #[test]
    fn every_row_keeps_its_currency() {
        let d = std::env::temp_dir().join(format!("cuzdone-currency-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let k = |a: &[&str]| run(&d, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let g = |i: usize| read(&d).unwrap()[i]["g"].clone();
        let id = |i: usize| read(&d).unwrap()[i]["id"].as_str().unwrap().to_string();
        let data = |currency: &str| fs::write(d.join("data.json"), json!({"aylik_gider_para": currency, "aylik_gider": {"aylar": {"2027-01": [
            {"kategori": "Ev", "isim": "a", "tutar": "1.500", "taksit": "", "para": "TRY"}, {"kategori": "Ev", "isim": "b", "tutar": "20", "taksit": "", "para": "USD"}, {"kategori": "Oyun", "isim": "c", "tutar": "5", "taksit": "", "para": "USD"}]}}}).to_string()).unwrap();
        k(&["ekle", "2027-02|Ev|a|5"]).unwrap();
        assert_eq!(g(0), json!(["2027-02", "Ev", "a", 5])); // before the first start the app gives it the chosen one
        data("TRY");
        k(&["ekle", "2027-02|Ev|b|5", "2027-02|Ev|c|9.99 USD", "2027-02|Ev|d|€7|1/3", "2027-02|Ev|e|3 TL|her ay"]).unwrap();
        assert_eq!((g(1), g(2), g(3), g(4)), (json!(["2027-02", "Ev", "b", 5, "", "TRY"]), json!(["2027-02", "Ev", "c", 9.99, "", "USD"]), json!(["2027-02", "Ev", "d", 7, "1/3", "EUR"]), json!(["2027-02", "Ev", "e", 3, "her ay", "TRY"])));
        assert!(k(&["ekle", "2027-02|Ev|a|5"]).unwrap().contains("DİKKAT") && k(&["ekle", "2027-02|Ev|a|5 usd"]).unwrap().ends_with("1 gider eklendi.")); // another currency is another expense
        assert!(k(&["ekle", "2027-02|Ev|a|5 elma"]).unwrap_err().contains("para birimi tanınmadı") && k(&["add", "2027-02|Ev|a|5 xyz"]).unwrap_err().contains("unknown currency"));
        assert!(k(&["ozet", "2027-01"]).unwrap().starts_with("2027-01: 3 gider, ₺1.500 + $25\n  Ev: ₺1.500 + $20\n  Oyun: $5\n"));
        data("USD");
        assert!(k(&["ozet", "2027-01"]).unwrap().starts_with("2027-01: 3 gider, $25 + ₺1.500")); // the new default comes first, amounts stay
        k(&["duzelt", &id(1), "2027-02|Ev|b|6"]).unwrap();
        k(&["duzelt", &id(2), "2027-02|Ev|c|8 GBP"]).unwrap();
        assert_eq!((g(1)[5].as_str(), g(2)[5].as_str()), (Some("TRY"), Some("GBP")));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn ready_names_are_those_of_the_page() {
        let page = include_str!("../../index.html");
        for (who, tr, en) in READY {
            assert!(page.contains(&format!("  {who}: [{{ tr: \"{tr}\", en: \"{en}\" }}")), "{who}");
        }
        assert_eq!(page.matches(": [{ tr: \"").count(), READY.len());
    }

    #[test]
    fn commands_know_the_wallets() {
        let d = std::env::temp_dir().join(format!("cuzdone-wallets-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let k = |a: &[&str]| run(&d, &a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(k(&["ekle", "--cuzdan", "Bebek", "2027-01|Ev|a|5"]).unwrap_err().contains("Olanlar: Kendim")); // before the first start
        let v = |name: &str, amount: &str| json!({"kategori": "Ev", "isim": name, "tutar": amount, "taksit": ""});
        let other = |id: &str, name: &str, who: &str, amount: &str| json!({"id": id, "name": name, "who": who, "data": {"aylar": {"2027-01": [v("x", amount)]}}});
        let list = json!([other("w1", "", "baby", "20"), {"id": "main", "name": "", "who": "self"}, other("w2", "Yazlık", "home", "300"), other("w3", "", "wife", "1"), other("w4", "", "husband", "2")]);
        fs::write(d.join("data.json"), json!({"aylik_gider": {"aylar": {"2027-01": [v("a", "5")]}}, "aylik_gider_cuzdanlar": list}).to_string()).unwrap();
        let sum = |name: &str| k(&["ozet", "--cuzdan", name]);
        for name in ["Bebek", "bebek", "BABY", "baby", "w1"] {
            assert_eq!(sum(name).unwrap(), "Cüzdan: Bebek\n2027-01: 1 gider, ₺20\n  Ev: ₺20", "{name}");
        }
        assert!(sum("YAZLIK").unwrap().contains("₺300") && k(&["ozet", "2027-01", "--wallet=yazlık"]).unwrap().contains("₺300"));
        assert!(sum("Ev").unwrap_err().contains("Böyle bir cüzdan yok: Ev\nOlanlar: Bebek, Kendim, Yazlık")); // renamed, so not "Ev" any more
        assert!(sum("Eşim").unwrap_err().contains("w3 = Eşim, w4 = Eşim") && sum("Wife").unwrap().contains("₺1"));
        assert_eq!(k(&["ozet"]).unwrap(), "2027-01: 1 gider, ₺5\n  Ev: ₺5"); // no wallet given: the main one, as before
        let all = k(&["summary", "--all"]).unwrap();
        assert!(all.starts_with("Wallet: Bebek\n2027-01: 1 expense(s), ₺20") && all.ends_with("All wallets\n2027-01: 5 expense(s), ₺328"), "{all}");
        let c = k(&["cuzdanlar", "2027-01"]).unwrap();
        assert!(c.contains("Bebek  | 1 gider, ₺20\nKendim | 1 gider, ₺5 (ana)") && c.ends_with("Bütün cüzdanlar: ₺328"), "{c}");
        // A row goes to its wallet and is seen only there
        assert!(k(&["add", "2027-02|Home|Toy|7", "--wallet", "Baby"]).unwrap().ends_with("1 added. Wallet: Bebek"));
        k(&["ekle", "2027-02|Home|Toy|7"]).unwrap();
        let l = read(&d).unwrap();
        assert_eq!((l[0]["w"].as_str(), l[1]["w"].as_str()), (Some("w1"), None));
        assert!(k(&["liste", "--cuzdan", "Bebek"]).unwrap().ends_with("1 gider, ₺7") && k(&["liste"]).unwrap().contains(l[1]["id"].as_str().unwrap()));
        assert!(sum("Bebek").unwrap().contains("1 gider henüz tabloda değil"));
        k(&["duzelt", l[0]["id"].as_str().unwrap(), "2027-02|Home|Toy|8"]).unwrap();
        assert_eq!((read(&d).unwrap()[0]["w"].as_str(), read(&d).unwrap()[0]["g"][3].as_i64()), (Some("w1"), Some(8)));
        for bad in [&["ozet", "--hepsi", "--cuzdan", "Bebek"][..], &["ekle", "--all", "2027-01|Ev|a|5"], &["sil", "x", "--wallet", "Baby"], &["ozet", "--wallet"], &["cuzdanlar", "x"]] {
            assert_eq!(k(bad).unwrap_err(), HELP, "{bad:?}");
        }
        fs::remove_dir_all(d).unwrap();
    }
}
