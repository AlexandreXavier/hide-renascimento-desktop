#!/usr/bin/env bash
# Makes a test machine of HIDE para Windows in VMware Fusion, on the external disk, ready for an
# unattended install (docs/release-pc.md, «The virtual machines»):
#
#   scripts/vm/windows-vm.sh Windows10 windows9-64  <Windows 10 ISO> en-GB
#   scripts/vm/windows-vm.sh Windows11 windows11-64 <Windows 11 ISO> pt-PT
#
# The last argument is the language of the ISO. The machine is EFI, 2 processors, 4 GB and a
# 64 GB disk, with its network card disconnected. Its first CD is the Windows ISO and its second
# a CD of its own with scripts/vm/autounattend.xml. It does not start the machine.
set -euo pipefail

if [ $# -ne 4 ]; then
  echo "usage: $0 NAME GUEST_OS WINDOWS_ISO UI_LANGUAGE" >&2
  exit 2
fi
NAME=$1 GUEST_OS=$2 ISO=$3 UI_LANGUAGE=$4
VMS=${HIDE_PC_VMS:-/Volumes/Vouga/HIDE-PC-VMs}
L="/Applications/VMware Fusion.app/Contents/Library"
HERE=$(cd "$(dirname "$0")" && pwd)

[ -f "$ISO" ] || { echo "no ISO at $ISO" >&2; exit 1; }
V="$VMS/$NAME.vmwarevm"
[ -e "$V/$NAME.vmx" ] && { echo "$V/$NAME.vmx already exists" >&2; exit 1; }
mkdir -p "$V/unattend"

sed "s/@UILANGUAGE@/$UI_LANGUAGE/g" "$HERE/autounattend.xml" > "$V/unattend/autounattend.xml"
xmllint --noout "$V/unattend/autounattend.xml"
hdiutil makehybrid -iso -joliet -default-volume-name UNATTEND -o "$V/unattend.iso" "$V/unattend" >/dev/null
"$L/vmware-vdiskmanager" -c -s 64GB -a lsilogic -t 0 "$V/$NAME.vmdk" >/dev/null

cat > "$V/$NAME.vmx" <<EOF
.encoding = "UTF-8"
config.version = "8"
virtualHW.version = "21"
displayName = "${NAME/Windows/Windows } HIDE"
guestOS = "$GUEST_OS"
firmware = "efi"
numvcpus = "2"
memsize = "4096"
sata0.present = "TRUE"
sata0:0.present = "TRUE"
sata0:0.fileName = "$NAME.vmdk"
sata0:1.present = "TRUE"
sata0:1.deviceType = "cdrom-image"
sata0:1.fileName = "$ISO"
sata0:1.startConnected = "TRUE"
sata0:2.present = "TRUE"
sata0:2.deviceType = "cdrom-image"
sata0:2.fileName = "unattend.iso"
sata0:2.startConnected = "TRUE"
ethernet0.present = "TRUE"
ethernet0.connectionType = "nat"
ethernet0.virtualDev = "e1000e"
ethernet0.startConnected = "FALSE"
ethernet0.addressType = "generated"
usb.present = "TRUE"
ehci.present = "TRUE"
usb_xhci.present = "TRUE"
sound.present = "TRUE"
sound.virtualDev = "hdaudio"
svga.vramSize = "268435456"
mks.enable3d = "TRUE"
pciBridge0.present = "TRUE"
pciBridge4.present = "TRUE"
pciBridge4.virtualDev = "pcieRootPort"
pciBridge4.functions = "8"
vmci0.present = "TRUE"
tools.syncTime = "TRUE"
bios.bootDelay = "0"
EOF
echo "$V/$NAME.vmx"
