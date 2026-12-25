class SidebarStore {
    expanded = $state(true);
    mobileOpen = $state(false);

    toggle() {
        this.expanded = !this.expanded;
    }

    setExpanded(v: boolean) {
        this.expanded = v;
    }

    toggleMobile() {
        this.mobileOpen = !this.mobileOpen;
    }

    closeMobile() {
        this.mobileOpen = false;
    }
}

export const sidebar = new SidebarStore();
