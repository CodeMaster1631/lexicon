import QtQuick
import QtTest
import org.kde.milou as Milou

Item {
    Milou.ResultsModel {
        id: results
        singleRunner: "io.github.example.Lexicon.Runner"
    }

    Repeater {
        id: rows
        model: results
        delegate: Item {
            required property string display
            required property string subtext
        }
    }

    TestCase {
        name: "KRunnerResults"

        function test_synthetic_result() {
            results.queryString = "define café"
            tryCompare(rows, "count", 1)
            compare(rows.itemAt(0).display, "Café — noun")
            compare(rows.itemAt(0).subtext, "Fixture definition for a café.")
        }
    }
}
