# The window of the disk image, for dmgbuild (../bundle.sh), which gives `app` and `folder`. The background is drawn by make-background.js.
import os

files = [defines["app"]]  # noqa: F821
symlinks = {"Applications": "/Applications"}
background = os.path.join(defines["folder"], "background.png")  # noqa: F821
icon = os.path.join(defines["app"], "Contents/Resources/Saga.icns")  # noqa: F821
format = "UDZO"

# The title bar takes 28 points of the height.
window_rect = ((240, 180), (660, 508))
default_view = "icon-view"
show_toolbar = False
show_status_bar = False
show_sidebar = False
show_pathbar = False
show_tab_view = False
arrange_by = None
icon_size = 112
text_size = 13
icon_locations = {"Saga.app": (180, 206), "Applications": (480, 206)}
