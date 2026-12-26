//! Textos do programa em cada idioma. Vale o escolhido na bandeja ou, sem escolha, o do sistema.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::preferencias;

pub struct Textos {
    pub codigo: &'static str,
    /// Nome no próprio idioma, para o menu.
    pub nome: &'static str,
    /// Fontes do sistema com a escrita do idioma, quando a do egui não a tem; vale a primeira que existir.
    fontes: &'static [&'static str],

    /// Na ordem da barra: selecionar, retângulo, elipse, linha, seta e texto.
    pub ferramentas: [&'static str; 6],
    /// Na ordem de `marcas::CORES`.
    pub cores: [&'static str; 6],
    pub cor: &'static str,
    pub espessura: &'static str,
    pub desfazer: &'static str,
    pub arraste: &'static str,
    pub copiar: &'static str,
    pub salvar: &'static str,
    pub cancelar: &'static str,

    pub descartar_titulo: &'static str,
    pub descartar_texto: &'static str,
    pub descartar: &'static str,
    pub continuar: &'static str,

    pub salvar_titulo: &'static str,
    pub imagem_png: &'static str,

    pub capturar: &'static str,
    pub abrir_com_windows: &'static str,
    pub idioma: &'static str,
    pub sair: &'static str,

    /// Seguido do caminho.
    pub erro_salvar: &'static str,
    pub erro_sem_monitor: &'static str,
    pub erro_monitores: &'static str,
    pub erro_janela: &'static str,
    pub erro_tecla: &'static str,
    pub erro_abrir_com_windows: &'static str,
}

/// O primeiro vale para sistemas em um idioma que não está aqui.
pub static IDIOMAS: [Textos; 9] = [
    Textos {
        codigo: "en",
        nome: "English",
        fontes: &[],
        ferramentas: ["Select", "Rectangle", "Ellipse", "Line", "Arrow", "Text"],
        cores: ["Red", "Yellow", "Green", "Blue", "Black", "White"],
        cor: "Color",
        espessura: "Thickness",
        desfazer: "Undo",
        arraste: "Drag to move",
        copiar: "Copy",
        salvar: "Save",
        cancelar: "Cancel",
        descartar_titulo: "Discard this screenshot?",
        descartar_texto: "The annotations you made will be lost.",
        descartar: "Discard",
        continuar: "Keep editing",
        salvar_titulo: "Save screenshot",
        imagem_png: "PNG image",
        capturar: "Capture (PrintScreen)",
        abrir_com_windows: "Start with Windows",
        idioma: "Language",
        sair: "Quit",
        erro_salvar: "Could not save to",
        erro_sem_monitor: "No monitor found.",
        erro_monitores: "The monitors changed during the capture.",
        erro_janela: "Window unavailable.",
        erro_tecla: "Could not use the PrintScreen key. Sidecrop is already open or another program is using this key.",
        erro_abrir_com_windows: "Could not change the Start with Windows setting.",
    },
    Textos {
        codigo: "pt",
        nome: "Português (Brasil)",
        fontes: &[],
        ferramentas: [
            "Selecionar",
            "Retângulo",
            "Elipse",
            "Linha",
            "Seta",
            "Texto",
        ],
        cores: ["Vermelho", "Amarelo", "Verde", "Azul", "Preto", "Branco"],
        cor: "Cor",
        espessura: "Espessura",
        desfazer: "Desfazer",
        arraste: "Arraste para mover",
        copiar: "Copiar",
        salvar: "Salvar",
        cancelar: "Cancelar",
        descartar_titulo: "Descartar o print?",
        descartar_texto: "As marcações que você fez serão perdidas.",
        descartar: "Descartar",
        continuar: "Continuar editando",
        salvar_titulo: "Salvar print",
        imagem_png: "Imagem PNG",
        capturar: "Capturar (PrintScreen)",
        abrir_com_windows: "Abrir com o Windows",
        idioma: "Idioma",
        sair: "Sair",
        erro_salvar: "Não foi possível salvar em",
        erro_sem_monitor: "Nenhum monitor encontrado.",
        erro_monitores: "Os monitores mudaram durante a captura.",
        erro_janela: "Janela indisponível.",
        erro_tecla: "Não foi possível usar a tecla PrintScreen. O Sidecrop já está aberto ou outro programa usa essa tecla.",
        erro_abrir_com_windows: "Não foi possível mudar a abertura com o Windows.",
    },
    Textos {
        codigo: "es",
        nome: "Español",
        fontes: &[],
        ferramentas: [
            "Seleccionar",
            "Rectángulo",
            "Elipse",
            "Línea",
            "Flecha",
            "Texto",
        ],
        cores: ["Rojo", "Amarillo", "Verde", "Azul", "Negro", "Blanco"],
        cor: "Color",
        espessura: "Grosor",
        desfazer: "Deshacer",
        arraste: "Arrastra para mover",
        copiar: "Copiar",
        salvar: "Guardar",
        cancelar: "Cancelar",
        descartar_titulo: "¿Descartar la captura?",
        descartar_texto: "Se perderán las marcas que hiciste.",
        descartar: "Descartar",
        continuar: "Seguir editando",
        salvar_titulo: "Guardar captura",
        imagem_png: "Imagen PNG",
        capturar: "Capturar (ImprPant)",
        abrir_com_windows: "Iniciar con Windows",
        idioma: "Idioma",
        sair: "Salir",
        erro_salvar: "No se pudo guardar en",
        erro_sem_monitor: "No se encontró ningún monitor.",
        erro_monitores: "Los monitores cambiaron durante la captura.",
        erro_janela: "Ventana no disponible.",
        erro_tecla: "No se pudo usar la tecla ImprPant. Sidecrop ya está abierto u otro programa usa esa tecla.",
        erro_abrir_com_windows: "No se pudo cambiar el inicio con Windows.",
    },
    Textos {
        codigo: "fr",
        nome: "Français",
        fontes: &[],
        ferramentas: [
            "Sélectionner",
            "Rectangle",
            "Ellipse",
            "Ligne",
            "Flèche",
            "Texte",
        ],
        cores: ["Rouge", "Jaune", "Vert", "Bleu", "Noir", "Blanc"],
        cor: "Couleur",
        espessura: "Épaisseur",
        desfazer: "Annuler le dernier",
        arraste: "Glisser pour déplacer",
        copiar: "Copier",
        salvar: "Enregistrer",
        cancelar: "Annuler",
        descartar_titulo: "Abandonner la capture ?",
        descartar_texto: "Vos annotations seront perdues.",
        descartar: "Abandonner",
        continuar: "Continuer l’édition",
        salvar_titulo: "Enregistrer la capture",
        imagem_png: "Image PNG",
        capturar: "Capturer (Impr. écran)",
        abrir_com_windows: "Lancer au démarrage de Windows",
        idioma: "Langue",
        sair: "Quitter",
        erro_salvar: "Impossible d’enregistrer dans",
        erro_sem_monitor: "Aucun écran trouvé.",
        erro_monitores: "Les écrans ont changé pendant la capture.",
        erro_janela: "Fenêtre indisponible.",
        erro_tecla: "Impossible d’utiliser la touche Impr. écran. Sidecrop est déjà ouvert ou un autre programme utilise cette touche.",
        erro_abrir_com_windows: "Impossible de modifier le lancement au démarrage de Windows.",
    },
    Textos {
        codigo: "de",
        nome: "Deutsch",
        fontes: &[],
        ferramentas: ["Auswählen", "Rechteck", "Ellipse", "Linie", "Pfeil", "Text"],
        cores: ["Rot", "Gelb", "Grün", "Blau", "Schwarz", "Weiß"],
        cor: "Farbe",
        espessura: "Strichstärke",
        desfazer: "Rückgängig",
        arraste: "Zum Verschieben ziehen",
        copiar: "Kopieren",
        salvar: "Speichern",
        cancelar: "Abbrechen",
        descartar_titulo: "Screenshot verwerfen?",
        descartar_texto: "Deine Markierungen gehen verloren.",
        descartar: "Verwerfen",
        continuar: "Weiter bearbeiten",
        salvar_titulo: "Screenshot speichern",
        imagem_png: "PNG-Bild",
        capturar: "Aufnehmen (Druck)",
        abrir_com_windows: "Mit Windows starten",
        idioma: "Sprache",
        sair: "Beenden",
        erro_salvar: "Speichern nicht möglich unter",
        erro_sem_monitor: "Kein Bildschirm gefunden.",
        erro_monitores: "Die Bildschirme haben sich während der Aufnahme geändert.",
        erro_janela: "Fenster nicht verfügbar.",
        erro_tecla: "Die Druck-Taste kann nicht verwendet werden. Sidecrop ist bereits geöffnet oder ein anderes Programm nutzt diese Taste.",
        erro_abrir_com_windows: "Der Start mit Windows konnte nicht geändert werden.",
    },
    Textos {
        codigo: "it",
        nome: "Italiano",
        fontes: &[],
        ferramentas: [
            "Seleziona",
            "Rettangolo",
            "Ellisse",
            "Linea",
            "Freccia",
            "Testo",
        ],
        cores: ["Rosso", "Giallo", "Verde", "Blu", "Nero", "Bianco"],
        cor: "Colore",
        espessura: "Spessore",
        desfazer: "Annulla ultima",
        arraste: "Trascina per spostare",
        copiar: "Copia",
        salvar: "Salva",
        cancelar: "Annulla",
        descartar_titulo: "Eliminare la cattura?",
        descartar_texto: "Le annotazioni fatte andranno perse.",
        descartar: "Elimina",
        continuar: "Continua a modificare",
        salvar_titulo: "Salva cattura",
        imagem_png: "Immagine PNG",
        capturar: "Cattura (Stamp)",
        abrir_com_windows: "Avvia con Windows",
        idioma: "Lingua",
        sair: "Esci",
        erro_salvar: "Impossibile salvare in",
        erro_sem_monitor: "Nessun monitor trovato.",
        erro_monitores: "I monitor sono cambiati durante la cattura.",
        erro_janela: "Finestra non disponibile.",
        erro_tecla: "Impossibile usare il tasto Stamp. Sidecrop è già aperto o un altro programma usa questo tasto.",
        erro_abrir_com_windows: "Impossibile modificare l’avvio con Windows.",
    },
    Textos {
        codigo: "ru",
        nome: "Русский",
        fontes: &[],
        ferramentas: [
            "Выбрать",
            "Прямоугольник",
            "Эллипс",
            "Линия",
            "Стрелка",
            "Текст",
        ],
        cores: ["Красный", "Жёлтый", "Зелёный", "Синий", "Чёрный", "Белый"],
        cor: "Цвет",
        espessura: "Толщина",
        desfazer: "Отменить действие",
        arraste: "Перетащите, чтобы сдвинуть",
        copiar: "Копировать",
        salvar: "Сохранить",
        cancelar: "Отмена",
        descartar_titulo: "Удалить снимок?",
        descartar_texto: "Сделанные пометки будут потеряны.",
        descartar: "Удалить",
        continuar: "Продолжить правку",
        salvar_titulo: "Сохранить снимок",
        imagem_png: "Изображение PNG",
        capturar: "Снимок (PrintScreen)",
        abrir_com_windows: "Запускать вместе с Windows",
        idioma: "Язык",
        sair: "Выход",
        erro_salvar: "Не удалось сохранить в",
        erro_sem_monitor: "Монитор не найден.",
        erro_monitores: "Мониторы изменились во время съёмки.",
        erro_janela: "Окно недоступно.",
        erro_tecla: "Не удалось использовать клавишу PrintScreen. Sidecrop уже открыт или эту клавишу использует другая программа.",
        erro_abrir_com_windows: "Не удалось изменить запуск вместе с Windows.",
    },
    Textos {
        codigo: "zh",
        nome: "简体中文",
        fontes: &[
            "C:/Windows/Fonts/msyh.ttc",
            "/System/Library/Fonts/PingFang.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ],
        ferramentas: ["选择", "矩形", "椭圆", "直线", "箭头", "文字"],
        cores: ["红色", "黄色", "绿色", "蓝色", "黑色", "白色"],
        cor: "颜色",
        espessura: "粗细",
        desfazer: "撤销",
        arraste: "拖动以移动",
        copiar: "复制",
        salvar: "保存",
        cancelar: "取消",
        descartar_titulo: "放弃这张截图？",
        descartar_texto: "你添加的标注将会丢失。",
        descartar: "放弃",
        continuar: "继续编辑",
        salvar_titulo: "保存截图",
        imagem_png: "PNG 图片",
        capturar: "截图 (PrintScreen)",
        abrir_com_windows: "开机时启动",
        idioma: "语言",
        sair: "退出",
        erro_salvar: "无法保存到",
        erro_sem_monitor: "未找到显示器。",
        erro_monitores: "截图过程中显示器发生了变化。",
        erro_janela: "窗口不可用。",
        erro_tecla: "无法使用 PrintScreen 键。Sidecrop 已在运行，或其他程序正在使用此键。",
        erro_abrir_com_windows: "无法更改开机启动设置。",
    },
    Textos {
        codigo: "ja",
        nome: "日本語",
        fontes: &[
            "C:/Windows/Fonts/YuGothM.ttc",
            "C:/Windows/Fonts/msgothic.ttc",
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ],
        ferramentas: ["選択", "四角形", "楕円", "直線", "矢印", "テキスト"],
        cores: ["赤", "黄", "緑", "青", "黒", "白"],
        cor: "色",
        espessura: "太さ",
        desfazer: "元に戻す",
        arraste: "ドラッグで移動",
        copiar: "コピー",
        salvar: "保存",
        cancelar: "キャンセル",
        descartar_titulo: "画像を破棄しますか？",
        descartar_texto: "追加した注釈は失われます。",
        descartar: "破棄",
        continuar: "編集を続ける",
        salvar_titulo: "スクリーンショットを保存",
        imagem_png: "PNG 画像",
        capturar: "キャプチャ (PrintScreen)",
        abrir_com_windows: "Windows と同時に起動",
        idioma: "言語",
        sair: "終了",
        erro_salvar: "保存できませんでした:",
        erro_sem_monitor: "モニターが見つかりません。",
        erro_monitores: "キャプチャ中にモニターの構成が変わりました。",
        erro_janela: "ウィンドウを利用できません。",
        erro_tecla: "PrintScreen キーを使用できません。Sidecrop が既に起動しているか、別のプログラムがこのキーを使用しています。",
        erro_abrir_com_windows: "Windows と同時に起動する設定を変更できませんでした。",
    },
];

static ATUAL: AtomicUsize = AtomicUsize::new(0);

/// Os textos no idioma em uso.
pub fn t() -> &'static Textos {
    &IDIOMAS[atual()]
}

pub fn atual() -> usize {
    ATUAL.load(Ordering::Relaxed)
}

pub fn iniciar() {
    let i = preferencias::idioma()
        .or_else(do_sistema)
        .filter(|&i| !IDIOMAS[i].precisa_de_fonte() || IDIOMAS[i].fonte().is_some());
    usar(i.unwrap_or(0));
}

pub fn usar(i: usize) {
    ATUAL.store(i, Ordering::Relaxed);
}

/// Troca o idioma e o guarda para as próximas vezes.
#[cfg(windows)]
pub fn definir(i: usize) {
    usar(i);
    preferencias::guardar_idioma(IDIOMAS[i].codigo);
}

/// Aceita "pt", "pt-BR" ou "pt_BR.UTF-8".
pub fn achar(codigo: &str) -> Option<usize> {
    let base = codigo.trim().split(['-', '_', '.']).next()?;
    IDIOMAS.iter().position(|t| t.codigo == base)
}

#[cfg(windows)]
fn do_sistema() -> Option<usize> {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut nome = [0u16; 85];
    // SAFETY: `nome` tem o tamanho informado, que é o máximo de um nome de idioma.
    let n = unsafe {
        let id = u32::from(GetUserDefaultUILanguage());
        LCIDToLocaleName(id, nome.as_mut_ptr(), nome.len() as i32, 0)
    };
    // O tamanho devolvido conta o zero final.
    achar(&String::from_utf16_lossy(
        &nome[..(n as usize).saturating_sub(1)],
    ))
}

#[cfg(not(windows))]
fn do_sistema() -> Option<usize> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty()))
        .and_then(|v| achar(&v))
}

impl Textos {
    pub fn precisa_de_fonte(&self) -> bool {
        !self.fontes.is_empty()
    }

    pub fn fonte(&self) -> Option<&'static Path> {
        self.fontes.iter().map(Path::new).find(|p| p.exists())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconhece_os_formatos_de_cada_sistema() {
        let codigo = |c| achar(c).map(|i| IDIOMAS[i].codigo);
        assert_eq!(
            ["pt-BR", "pt_PT.UTF-8", "en", "zh-Hans-CN", "ko-KR", "C", ""].map(codigo),
            [
                Some("pt"),
                Some("pt"),
                Some("en"),
                Some("zh"),
                None,
                None,
                None
            ]
        );
    }
}
