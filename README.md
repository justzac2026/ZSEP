# ZSEP
## 1. Introduction
![zsep logo](icon.svg)

ZSEP (Zac's Sandboxed Enviroment Program) is a simple program built on Podman to run sandboxes. It supports 10+ Linux distributions like Ubuntu, Fedora and Arch Linux.
## 2. System Requirements
- **OS**: Linux or WSL2
- **Memory**: 100MB or above
- **Storage**: 1GB or above (plus images)
- **Internet**: Required for setup and making of sandbox only
## 3. Installation
Run the command below:
```bash
curl -fsSL "https://raw.githubusercontent.com/justzac2026/ZSEP/master/install.sh" | bash
```
Make sure you have installed Rust, and podman to complete the installation.
## 4. Usage
Run the command `zsep --help`
It will give you help for the commands.
Once you have entered the console, run `/help` for a list of commands to use if you need to.
## 5. Adding a user
Adding a user is complicated in docker images. Here is the script to add a user.
**MAKE SURE YOU INSTALLED bash, sudo BEFORE CONTINUING.**
Replace "user" in the first line with any username you want.
```bash
user="user" &&\
adduser -s /bin/bash "$user" &&\
echo "$user ALL=(ALL) NOPASSWD: ALL" > "/etc/sudoers.d/$user" &&\
chmod 440 "/etc/sudoers.d/$user" &&\
echo 'PS1="\u@\h:\w\$ "' > "/home/$user/.bashrc" &&\
echo "[ -f ~/.bashrc ] && . ~/.bashrc" > "/home/$user/.profile" &&\
chown "$user:$user" "/home/$user/.bashrc" "/home/$user/.profile"
```
To log in, run `su - user`
To log out, run `exit`
You can change when you want if you would like to configure user settings.
