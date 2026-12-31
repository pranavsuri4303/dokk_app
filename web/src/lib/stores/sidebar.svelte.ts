import { layout } from "./layout.svelte";

class SidebarStore {
    get expanded() {
        return !layout.sidebarCollapsed;
    }

    get mobileOpen() {
        return layout.drawerOpen;
    }

    toggle() {
        layout.toggleSidebar();
    }

    setExpanded(v: boolean) {
        layout.setSidebarExpanded(v);
    }

    toggleMobile() {
        layout.toggleSidebar();
    }

    closeMobile() {
        layout.closeDrawer();
    }
}

export const sidebar = new SidebarStore();
