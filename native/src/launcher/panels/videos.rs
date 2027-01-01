use super::{Choice, Command, Home, Sheet};
use std::path::Path;

pub fn menu(h: &Home) -> Sheet {
    use crate::library::videos::VideoSort;
    let mut choices = vec![Choice::new(
        "folder-open-fill",
        "Choose video folder",
        Command::Route(crate::launcher::home::Route::VideoFolder),
    )];
    if !h.prefs.string("videoFolder").is_empty() {
        choices.push(Choice::new(
            "folder-minus",
            "Forget video folder",
            Command::VideoForget,
        ));
    }
    for (order, label) in [
        (VideoSort::Watched, "Sort by recently watched"),
        (VideoSort::Downloaded, "Sort by recently downloaded"),
    ] {
        choices.push(
            Choice::new("sort-descending", label, Command::VideoSort(order))
                .checked(h.video_sort() == order),
        );
    }
    choices.push(Choice::new("", "Cancel", Command::Back));
    Sheet::list("Videos", choices)
}

pub fn options(h: &Home, path: &Path) -> Sheet {
    let name = h
        .videos
        .iter()
        .find(|v| v.path == path)
        .map(|v| v.title())
        .unwrap_or_else(|| path.display().to_string());
    let label = if h.video_watched(path) {
        "Mark as unwatched"
    } else {
        "Mark as watched"
    };
    Sheet::list(
        name,
        vec![
            Choice::new(
                "check-fat-duotone",
                label,
                Command::VideoToggle(path.to_owned()),
            ),
            Choice::new(
                "trash",
                "Delete video",
                Command::VideoDeleteConfirm(path.to_owned()),
            ),
            Choice::new("", "Cancel", Command::Back),
        ],
    )
}

pub fn confirm(path: &Path) -> Sheet {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Sheet::prompt(
        "Delete video?",
        format!("Permanently delete {name} from the shared folder?"),
        "Delete",
        Command::VideoDelete(path.to_owned()),
    )
}
