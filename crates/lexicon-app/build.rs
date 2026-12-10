use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("io.github.example.Lexicon").qml_file("src/qml/Main.qml"),
    )
    .build();
}
