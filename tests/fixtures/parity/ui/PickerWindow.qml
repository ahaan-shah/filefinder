import QtQuick
Item {
    IpcHandler {
        target: "filefinderpicker"
        function ready(): bool { return true }
    }
}
