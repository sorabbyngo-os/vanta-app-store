use std::{env, fs, path::PathBuf, rc::Rc};

use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label, ListBox, ListBoxRow, Orientation,
    ScrolledWindow, Stack, StackTransitionType,
};
use store_catalog::parse_appstream;
use store_core::Application as StoreApplication;

const APPLICATION_ID: &str = "org.sorabbyngo.AppStore";
const DEFAULT_CATALOG: &str = "/usr/share/sorabbyngo-app-store/catalog.xml";

fn catalog_path() -> PathBuf {
    env::var_os("SORABBYNGO_APPSTORE_CATALOG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CATALOG))
}

fn load_catalog() -> Result<Vec<StoreApplication>, String> {
    let path = catalog_path();
    let xml = fs::read_to_string(&path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let report = parse_appstream(&xml)
        .map_err(|error| format!("Could not parse application catalog: {error}"))?;

    Ok(report.applications)
}

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn add_label(container: &GtkBox, value: &str, css_class: Option<&str>) {
    let label = Label::new(Some(value));
    label.set_xalign(0.0);
    label.set_wrap(true);

    if let Some(class) = css_class {
        label.add_css_class(class);
    }

    container.append(&label);
}

fn show_application_details(container: &GtkBox, stack: &Stack, application: &StoreApplication) {
    clear_box(container);

    let header = GtkBox::new(Orientation::Horizontal, 12);
    let back = Button::with_label("← Back to Discover");
    back.add_css_class("flat");
    header.append(&back);
    container.append(&header);

    add_label(container, &application.name, Some("title-1"));
    add_label(container, &application.summary, Some("title-3"));

    let publisher_status = if application.publisher.verified {
        "Publisher identity verified by Sorabbyngo"
    } else {
        "Publisher identity not verified"
    };

    add_label(
        container,
        &format!("Publisher: {}", application.publisher.name),
        None,
    );
    add_label(container, publisher_status, Some("dim-label"));

    add_label(container, "About this application", Some("title-2"));
    add_label(container, &application.description, None);

    add_label(container, "Package information", Some("title-2"));
    add_label(
        container,
        &format!("RPM package: {}", application.package.id.0),
        None,
    );

    if let Some(version) = &application.package.available_version {
        add_label(container, &format!("Available version: {version}"), None);
    }

    if let Some(license) = &application.license {
        add_label(container, &format!("License: {license}"), None);
    }

    add_label(container, "Categories", Some("title-2"));

    let categories = if application.categories.is_empty() {
        "No categories provided".to_string()
    } else {
        application
            .categories
            .iter()
            .map(|category| category.0.as_str())
            .collect::<Vec<_>>()
            .join(" · ")
    };

    add_label(container, &categories, None);

    if let Some(url) = &application.project_url {
        add_label(container, "Project website", Some("title-2"));
        add_label(container, url, None);
    }

    if !application.screenshots.is_empty() {
        add_label(container, "Screenshots", Some("title-2"));

        for screenshot in &application.screenshots {
            if let Some(caption) = &screenshot.caption {
                add_label(container, caption, None);
            }

            add_label(container, &screenshot.url, Some("dim-label"));
        }
    }

    let note = Label::new(Some(
        "Installation will be available when the native RPM package backend is integrated.",
    ));
    note.set_xalign(0.0);
    note.set_wrap(true);
    note.add_css_class("dim-label");
    note.set_margin_top(16);
    container.append(&note);

    back.connect_clicked({
        let stack = stack.clone();
        move |_| stack.set_visible_child_name("discover")
    });
}

fn populate_applications(list: &ListBox, applications: &[StoreApplication], query: &str) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    let query = query.trim().to_lowercase();
    let mut visible_count = 0;

    for (index, application) in applications.iter().enumerate() {
        let matches = query.is_empty()
            || application.name.to_lowercase().contains(&query)
            || application.summary.to_lowercase().contains(&query)
            || application.package.id.0.to_lowercase().contains(&query)
            || application.publisher.name.to_lowercase().contains(&query);

        if !matches {
            continue;
        }

        let row = ListBoxRow::new();
        row.set_widget_name(&index.to_string());

        let details = GtkBox::new(Orientation::Vertical, 5);
        details.set_margin_top(12);
        details.set_margin_bottom(12);
        details.set_margin_start(16);
        details.set_margin_end(16);

        add_label(&details, &application.name, Some("heading"));
        add_label(&details, &application.summary, None);

        add_label(
            &details,
            &format!(
                "{} · {}",
                application.publisher.name, application.package.id.0
            ),
            Some("dim-label"),
        );

        row.set_child(Some(&details));
        list.append(&row);
        visible_count += 1;
    }

    if visible_count == 0 {
        let empty = Label::new(Some(if query.is_empty() {
            "No applications are available in this catalog."
        } else {
            "No applications match your search."
        }));

        empty.set_margin_top(32);
        empty.add_css_class("dim-label");
        list.append(&empty);
    }
}

fn build_ui(application: &Application) {
    let window = ApplicationWindow::builder()
        .application(application)
        .title("Sorabbyngo App Store")
        .default_width(1100)
        .default_height(720)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("app-store");

    let header = GtkBox::new(Orientation::Horizontal, 16);
    header.set_margin_top(18);
    header.set_margin_bottom(18);
    header.set_margin_start(24);
    header.set_margin_end(24);

    let title = Label::new(Some("Sorabbyngo App Store"));
    title.add_css_class("title-1");
    title.set_xalign(0.0);

    header.append(&title);
    root.append(&header);

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(180);
    stack.set_vexpand(true);

    let discover = GtkBox::new(Orientation::Vertical, 12);
    discover.set_margin_top(8);
    discover.set_margin_bottom(24);
    discover.set_margin_start(28);
    discover.set_margin_end(28);

    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some("Search applications"));
    search.set_width_chars(32);

    let heading = Label::new(Some("Discover applications"));
    heading.add_css_class("title-2");
    heading.set_xalign(0.0);

    let status = Label::new(None);
    status.set_xalign(0.0);
    status.add_css_class("dim-label");

    let list = ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::None);
    list.add_css_class("boxed-list");

    let scroll = ScrolledWindow::builder().vexpand(true).child(&list).build();

    let applications = match load_catalog() {
        Ok(applications) => {
            status.set_text(&format!("{} applications available", applications.len()));
            applications
        }
        Err(error) => {
            status.set_text(&error);
            Vec::new()
        }
    };

    let applications = Rc::new(applications);
    populate_applications(&list, &applications, "");

    let detail_page = GtkBox::new(Orientation::Vertical, 16);
    detail_page.set_margin_top(24);
    detail_page.set_margin_bottom(24);
    detail_page.set_margin_start(32);
    detail_page.set_margin_end(32);

    let detail_scroll = ScrolledWindow::builder()
        .vexpand(true)
        .child(&detail_page)
        .build();

    stack.add_named(&discover, Some("discover"));
    stack.add_named(&detail_scroll, Some("details"));

    let search_list = list.clone();
    let search_applications = Rc::clone(&applications);

    search.connect_search_changed(move |entry| {
        populate_applications(&search_list, &search_applications, entry.text().as_str());
    });

    list.connect_row_activated({
        let applications = Rc::clone(&applications);
        let detail_page = detail_page.clone();
        let stack = stack.clone();

        move |_, row| {
            let Ok(index) = row.widget_name().parse::<usize>() else {
                return;
            };

            let Some(application) = applications.get(index) else {
                return;
            };

            show_application_details(&detail_page, &stack, application);
            stack.set_visible_child_name("details");
        }
    });

    discover.append(&heading);
    discover.append(&search);
    discover.append(&status);
    discover.append(&scroll);

    root.append(&stack);

    window.set_child(Some(&root));
    window.present();
}

fn main() {
    let application = Application::builder()
        .application_id(APPLICATION_ID)
        .build();

    application.connect_activate(build_ui);
    application.run();
}
