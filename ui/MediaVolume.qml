import QtQuick
import "." as Filefinder

// Media040's level on the Quick Look strip: a track that sets Filefinder.MediaSound's volume live and stores it on release; mute leaves it alone.
Filefinder.MediaTrack {
    id: root

    // Any contact at all, so a host that hides the strip over a video can re-arm its own timer.
    signal touched()

    // True while this track's own press holds the level, so closing Quick Look under a button still down lets it go.
    property bool pressing: false

    fraction: Filefinder.MediaSound.volume / 100

    Component.onDestruction: if (root.pressing) Filefinder.MediaSound.held = -1

    Accessible.role: Accessible.Slider
    Accessible.name: "Volume"
    // A screen reader steps the level by 5 and stores it as a release would.
    Accessible.onIncreaseAction: root.nudge(5)
    Accessible.onDecreaseAction: root.nudge(-5)

    function nudge(delta) {
        Filefinder.MediaSound.setVolume(Math.max(0, Math.min(100, Filefinder.MediaSound.volume + delta)))
        Filefinder.MediaSound.keepVolume()
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onPressed: function (mouse) {
            root.pressing = true
            root.touched()
            Filefinder.MediaSound.setVolume(Math.round(100 * root.fractionAt(mouse.x)))
        }
        onPositionChanged: function (mouse) {
            root.touched()
            if (pressed)
                Filefinder.MediaSound.setVolume(Math.round(100 * root.fractionAt(mouse.x)))
        }
        onReleased: {
            root.pressing = false
            root.touched()
            Filefinder.MediaSound.keepVolume()
        }
        // A stolen grab ends the drag like a release, so the level heard is the level kept.
        onCanceled: {
            root.pressing = false
            Filefinder.MediaSound.keepVolume()
        }
    }
}
