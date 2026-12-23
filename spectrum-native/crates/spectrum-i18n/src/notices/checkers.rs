//! Notices from spectrum-checkers (language names, dictionary installs, LanguageTool).
//!
//! Add a string as `notices.rs` says.

mod en_au;
mod zh_cn;
mod zh_tw;
crate::area! {
    /// A string of this area.
    pub enum Key {
        /// Language names: the last one joined on ({rest} is the others).
        NameListAnd,
        /// Between language names.
        NameSeparator,
        /// Spelling: a word not in the dictionary ({dictionary} is its tag).
        NotInDictionary,
        /// Spelling: a Simplified character in Traditional Chinese.
        SimplifiedCharacter,
        /// Install: a language with no dictionary.
        NoDictionary,
        /// Install: a dictionary in an encoding Spectrum can't read.
        DictionaryEncoding,
        /// Install: a dictionary that failed its self-test.
        DictionarySelfTest,
        /// Install: no LanguageTool for this computer.
        NoJava,
        /// Install: a Java download without java.
        JavaMissing,
        /// LanguageTool not downloaded.
        LtNotDownloaded,
        /// LanguageTool couldn't start.
        LtCouldntStart,
        /// LanguageTool's server stopped.
        LtStopped,
        /// LanguageTool's server exited with a code.
        LtStoppedCode,
        /// LanguageTool's server was killed.
        LtStoppedSignal,
        /// LanguageTool took too long to start.
        LtTooSlowToStart,
        /// A LanguageTool check timed out.
        LtTooSlow,
        /// A LanguageTool check broke off.
        LtStoppedEarly,
        /// LanguageTool answered with an HTTP error.
        LtCouldntCheck,
        /// LanguageTool's answer couldn't be read.
        LtUnreadable,
        /// The language af's name.
        LangAf,
        /// The language an's name.
        LangAn,
        /// The language ar's name.
        LangAr,
        /// The language as's name.
        LangAs,
        /// The language ast's name.
        LangAst,
        /// The language be's name.
        LangBe,
        /// The language bg's name.
        LangBg,
        /// The language bn's name.
        LangBn,
        /// The language br's name.
        LangBr,
        /// The language ca's name.
        LangCa,
        /// The language ckb's name.
        LangCkb,
        /// The language crh's name.
        LangCrh,
        /// The language cs's name.
        LangCs,
        /// The language cy's name.
        LangCy,
        /// The language da's name.
        LangDa,
        /// The language de's name.
        LangDe,
        /// The language el's name.
        LangEl,
        /// The language en-AU's name.
        LangEnAu,
        /// The language en-CA's name.
        LangEnCa,
        /// The language en-GB's name.
        LangEnGb,
        /// The language en-IN's name.
        LangEnIn,
        /// The language en-US's name.
        LangEnUs,
        /// The language eo's name.
        LangEo,
        /// The language es's name.
        LangEs,
        /// The language et's name.
        LangEt,
        /// The language eu's name.
        LangEu,
        /// The language fa's name.
        LangFa,
        /// The language fo's name.
        LangFo,
        /// The language fr's name.
        LangFr,
        /// The language fur's name.
        LangFur,
        /// The language fy's name.
        LangFy,
        /// The language ga's name.
        LangGa,
        /// The language gd's name.
        LangGd,
        /// The language gl's name.
        LangGl,
        /// The language gu's name.
        LangGu,
        /// The language he's name.
        LangHe,
        /// The language hi's name.
        LangHi,
        /// The language hr's name.
        LangHr,
        /// The language hu's name.
        LangHu,
        /// The language hy's name.
        LangHy,
        /// The language hyw's name.
        LangHyw,
        /// The language ia's name.
        LangIa,
        /// The language id's name.
        LangId,
        /// The language ie's name.
        LangIe,
        /// The language is's name.
        LangIs,
        /// The language it's name.
        LangIt,
        /// The language ja's name.
        LangJa,
        /// The language ka's name.
        LangKa,
        /// The language km's name.
        LangKm,
        /// The language kmr's name.
        LangKmr,
        /// The language kn's name.
        LangKn,
        /// The language ko's name.
        LangKo,
        /// The language la's name.
        LangLa,
        /// The language lb's name.
        LangLb,
        /// The language lij's name.
        LangLij,
        /// The language lt's name.
        LangLt,
        /// The language ltg's name.
        LangLtg,
        /// The language lv's name.
        LangLv,
        /// The language mk's name.
        LangMk,
        /// The language mn's name.
        LangMn,
        /// The language mr's name.
        LangMr,
        /// The language nb's name.
        LangNb,
        /// The language nds's name.
        LangNds,
        /// The language ne's name.
        LangNe,
        /// The language nl's name.
        LangNl,
        /// The language nn's name.
        LangNn,
        /// The language oc's name.
        LangOc,
        /// The language pl's name.
        LangPl,
        /// The language pt-BR's name.
        LangPtBr,
        /// The language pt-PT's name.
        LangPtPt,
        /// The language ro's name.
        LangRo,
        /// The language ru's name.
        LangRu,
        /// The language si's name.
        LangSi,
        /// The language sk's name.
        LangSk,
        /// The language sl's name.
        LangSl,
        /// The language sq's name.
        LangSq,
        /// The language sr-Cyrl's name.
        LangSrCyrl,
        /// The language sr-Latn's name.
        LangSrLatn,
        /// The language sv's name.
        LangSv,
        /// The language sw's name.
        LangSw,
        /// The language ta's name.
        LangTa,
        /// The language te's name.
        LangTe,
        /// The language th's name.
        LangTh,
        /// The language tk's name.
        LangTk,
        /// The language tl's name.
        LangTl,
        /// The language tr's name.
        LangTr,
        /// The language uk's name.
        LangUk,
        /// The language vi's name.
        LangVi,
        /// The language zh-CN's name.
        LangZhCn,
        /// The language zh-TW's name.
        LangZhTw,
    }
}
