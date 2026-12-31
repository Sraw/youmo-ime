//! What the installer's script has to keep to, and makensis does not look at.

const SCRIPT: &str = include_str!("../installer/youmo.nsi");

/// The variable of the page for the folder is no place to keep anything: NSIS writes the page's box into it, after the
/// page's own function has run too.
fn misused(script: &str) -> Vec<String> {
    let lines: Vec<&str> = script.lines().map(str::trim).filter(|l| !l.starts_with([';', '#'])).collect();
    let variables: Vec<&str> = lines
        .iter()
        .filter(|l| l.contains("DIRECTORYPAGE_VARIABLE") || l.to_ascii_lowercase().starts_with("dirvar"))
        .filter_map(|l| l.split_whitespace().last())
        .collect();
    assert!(!variables.is_empty(), "no variable of a page for the folder is found");
    let (mut function, mut found) = ("", Vec::new());
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["Function", name] => function = name,
            ["FunctionEnd"] => function = "",
            _ => {}
        }
        let names_it = line
            .split('$')
            .skip(1)
            .map(|rest| rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or_default())
            .any(|name| variables.iter().any(|v| v[1..].eq_ignore_ascii_case(name)));
        let may = match function {
            "" => line.starts_with("!define MUI_DIRECTORYPAGE_VARIABLE "),
            "before" => true,
            "prepare" => line.contains(r#"youmo-setup.exe" place "#),
            _ => false,
        };
        if names_it && !may {
            found.push(line.to_owned());
        }
    }
    found
}

#[test]
fn a_place_that_will_not_do_is_said_and_not_greyed_out() {
    let page = SCRIPT.split("!insertmacro MUI_PAGE_DIRECTORY").next().unwrap();
    assert!(page.lines().any(|l| l.trim() == "!define MUI_DIRECTORYPAGE_VERIFYONLEAVE"));
}

#[test]
fn what_the_page_writes_into_is_read_only_to_ask_for_the_place() {
    assert_eq!(misused(SCRIPT), Vec::<String>::new());
    let page = "!define MUI_DIRECTORYPAGE_VARIABLE $Chosen\n";
    for wrong in [
        "Section\nSetOutPath $Chosen\nSectionEnd",
        "Function prepare\nReadRegStr $chosen HKLM \"a\" \"Place\"\nFunctionEnd",
        "LangString Again ${EN} \"It is in $Chosen now.\"",
    ] {
        assert_eq!(misused(&format!("{page}{wrong}")).len(), 1, "{wrong}");
    }
    assert!(misused(&format!("{page}; $Chosen\nSetOutPath $ChosenBefore")).is_empty());
}

// what is above it may be a user's, and only youmo-setup looks where a path leads
#[test]
fn nothing_in_the_chosen_place_is_deleted_or_made_to_be_open_by_the_script() {
    let does = |l: &&str| {
        let deletes = ["Delete ", "RMDir ", "Rename "].iter().any(|d| l.starts_with(d));
        l.contains("$Place") && (deletes || l.starts_with("FileOpen ") && !l.ends_with(" r"))
    };
    assert_eq!(SCRIPT.lines().map(str::trim).filter(does).collect::<Vec<_>>(), Vec::<&str>::new());
}
