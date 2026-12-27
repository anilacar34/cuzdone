// Translations for the app's own screens and error messages. The page's texts are in EN inside index.html.
let LANG = "/*DIL*/";
const translate = m => LANG !== "en" ? m : [
  ["Şifre yanlış.", "Wrong password."],
  ["Şifre dosyası okunamadı", "Could not read the password file"],
  ["Terminalden --no-password ile açıp şifreyi yeniden koy.", "Open the app from a terminal with --no-password and set the password again."],
  ["Şifre boş olamaz.", "The password cannot be empty."],
  ["Şifre kaydedilemedi", "Could not save the password"], ["Şifre kaldırılamadı", "Could not remove the password"],
  ["Son değişiklik kaydedilmedi, veri beklenen biçimde değil", "The last change was not saved, the data is not in the expected format"],
  ["Yedekten dönülemedi", "Could not restore the backup"], ["disk yanıt vermiyor", "the disk is not responding"],
  ["Kaydedildi ama yedek alınamadı", "Saved, but the backup failed"], ["Kaydedilemedi", "Could not save"],
  ["Uygulamayı kapatma, yeniden deneniyor.", "Keep the app open, trying again."],
  ["Son değişiklikler kaydedilemedi", "The last changes could not be saved"],
  ["Şimdi kapatırsan kaybolurlar.", "They will be lost if you close now."], ["Yine de kapat", "Close anyway"],
  ["added.json okunamadı", "Could not read added.json"], ["added.json bozuk", "added.json is damaged"],
  ["data.json bulunamadı.", "data.json was not found."], ["data.json bozulmuş", "data.json is damaged"],
  ["Son sağlam yedekten devam edebilirsin:", "You can continue from the last good backup:"], ["Sağlam yedek de bulunamadı.", "No good backup was found either."],
  ["Son yedekten devam et: ", "Continue from the last backup: "], [", günün başı", ", start of day"],
  ["Kayıtlar açılamadı", "Could not open your records"], ["Yedek kullanmadan", "Without a backup"], ["Boş tabloyla başla", "Start with an empty table"],
  ["Bozuk dosya silinmez, yedek klasöründe saklanır. Sohbetten eklenen giderler tabloya kendiliğinden geri gelir.", "The damaged file is not deleted, it is kept in the backup folder. Expenses added from chat come back to the table on their own."],
].reduce((s, [tr, en]) => s.replaceAll(tr, en), m);
