export interface NavItem {
  label: string;
  to: string;
  icon: string;
}

export interface NavSection {
  title: string;
  items: NavItem[];
}

export function getNavForRole(role: string, authenticated: boolean): {
  sections: NavSection[];
  bottomTabs: NavItem[];
} {
  if (!authenticated) {
    return {
      sections: [
        {
          title: 'Explore Property',
          items: [
            { label: 'Home & Offers', to: '/', icon: 'home' },
            { label: 'Suites & Rooms', to: '/rooms', icon: 'bed' },
            { label: 'Dining & Menu', to: '/menu', icon: 'utensils' },
            { label: 'Spa & Facilities', to: '/facilities', icon: 'sparkles' },
            { label: 'Banquets & Events', to: '/events/banquets', icon: 'calendar' },
            { label: 'Guest Reviews', to: '/reviews', icon: 'star' },
            { label: 'Sign In / Join', to: '/login', icon: 'logIn' },
          ],
        },
      ],
      bottomTabs: [
        { label: 'Home', to: '/', icon: 'home' },
        { label: 'Rooms', to: '/rooms', icon: 'bed' },
        { label: 'Dining', to: '/menu', icon: 'utensils' },
        { label: 'Sign In', to: '/login', icon: 'logIn' },
      ],
    };
  }

  const r = role.toLowerCase();

  if (r === 'admin' || r === 'super_admin') {
    const superItems: NavItem[] = r === 'super_admin'
      ? [
          { label: 'Global Settings', to: '/super-admin/settings', icon: 'settings' },
          { label: 'Audit Logs', to: '/super-admin/audit-log', icon: 'shield' },
          { label: 'Super Admins & Impersonate', to: '/super-admin/admins', icon: 'users' },
        ]
      : [
          { label: 'Audit Logs', to: '/super-admin/audit-log', icon: 'shield' },
        ];
    return {
      sections: [
        {
          title: 'Executive Suite',
          items: [
            { label: 'Admin Dashboard', to: '/admin', icon: 'layoutDashboard' },
            { label: 'Manager Ops', to: '/manager', icon: 'activity' },
            { label: 'Revenue Analytics', to: '/admin/analytics', icon: 'barChart' },
            { label: 'Staff Roster', to: '/admin/staff', icon: 'users' },
            { label: 'Invite Staff', to: '/admin/staff/invite', icon: 'userPlus' },
          ],
        },
        {
          title: 'Property & Catalog',
          items: [
            { label: 'Manage Rooms', to: '/admin/rooms', icon: 'bed' },
            { label: 'Manage Menu', to: '/admin/menu', icon: 'utensils' },
            { label: 'Manage Facilities', to: '/admin/facilities', icon: 'sparkles' },
            { label: 'Catalog Proposals', to: '/admin/proposals', icon: 'star' },
            { label: 'All Bookings', to: '/admin/bookings', icon: 'calendar' },
            { label: 'Newsletter & CRM', to: '/admin/newsletter', icon: 'mail' },
            { label: 'Refund Approvals', to: '/admin/refunds', icon: 'creditCard' },
          ],
        },
        {
          title: 'Live Portals',
          items: [
            { label: 'Front Desk Board', to: '/staff/front-desk', icon: 'key' },
            { label: 'Kitchen KDS', to: '/staff/kitchen', icon: 'chefHat' },
            { label: 'Housekeeping', to: '/staff/housekeeping', icon: 'brush' },
            { label: 'Security', to: '/staff/security', icon: 'shieldAlert' },
            ...superItems,
          ],
        },
      ],
      bottomTabs: [
        { label: 'Admin', to: '/admin', icon: 'layoutDashboard' },
        { label: 'Desk', to: '/staff/front-desk', icon: 'key' },
        { label: 'Analytics', to: '/admin/analytics', icon: 'barChart' },
        { label: 'Staff', to: '/admin/staff', icon: 'users' },
      ],
    };
  }

  if (r === 'manager') {
    return {
      sections: [
        {
          title: 'Operations Command',
          items: [
            { label: 'Manager Console', to: '/manager', icon: 'layoutDashboard' },
            { label: 'Occupancy Calendar', to: '/manager/calendar', icon: 'calendar' },
            { label: 'Broadcasts', to: '/manager/announcements', icon: 'megaphone' },
            { label: 'Reports & CSV', to: '/manager/reports', icon: 'fileText' },
            { label: 'Staff Shifts & Expenses', to: '/manager/shifts', icon: 'clock' },
          ],
        },
        {
          title: 'Departments',
          items: [
            { label: 'Front Desk', to: '/staff/front-desk', icon: 'key' },
            { label: 'Kitchen KDS', to: '/staff/kitchen', icon: 'chefHat' },
            { label: 'Housekeeping', to: '/staff/housekeeping', icon: 'brush' },
            { label: 'Maintenance', to: '/staff/maintenance', icon: 'wrench' },
            { label: 'Accounts Ledger', to: '/accounts/ledger', icon: 'creditCard' },
          ],
        },
      ],
      bottomTabs: [
        { label: 'Console', to: '/manager', icon: 'layoutDashboard' },
        { label: 'Calendar', to: '/manager/calendar', icon: 'calendar' },
        { label: 'Broadcast', to: '/manager/announcements', icon: 'megaphone' },
        { label: 'Reports', to: '/manager/reports', icon: 'fileText' },
      ],
    };
  }

  if (r === 'front_desk') {
    return {
      sections: [
        {
          title: 'Front Office',
          items: [
            { label: 'Front Desk Queue', to: '/staff/front-desk', icon: 'key' },
            { label: 'Room Board', to: '/rooms', icon: 'bed' },
            { label: 'Walk-In Check-in', to: '/frontdesk/walkin', icon: 'userPlus' },
            { label: 'Night Audit', to: '/frontdesk/night-audit', icon: 'moon' },
            { label: 'Guest Directory', to: '/frontdesk/guests', icon: 'users' },
            { label: 'Events Calendar', to: '/events/calendar', icon: 'calendar' },
            { label: 'Propose Room / Feature', to: '/staff/proposals', icon: 'sparkles' },
          ],
        },
      ],
      bottomTabs: [
        { label: 'Desk', to: '/staff/front-desk', icon: 'key' },
        { label: 'Rooms', to: '/rooms', icon: 'bed' },
        { label: 'Walk-In', to: '/frontdesk/walkin', icon: 'userPlus' },
        { label: 'Audit', to: '/frontdesk/night-audit', icon: 'moon' },
      ],
    };
  }

  if (['kitchen', 'chef', 'waiter', 'room_service', 'cashier'].includes(r)) {
    return {
      sections: [
        {
          title: 'Culinary & POS',
          items: [
            { label: 'Kitchen KDS', to: '/staff/kitchen', icon: 'chefHat' },
            { label: 'Menu 86 Control', to: '/staff/kitchen/menu', icon: 'bookOpen' },
            { label: 'Propose Recipe', to: '/staff/proposals', icon: 'sparkles' },
            { label: 'Tables Floorplan', to: '/dining/tables', icon: 'utensils' },
            { label: 'Room Service Queue', to: '/staff/room-service', icon: 'bell' },
            { label: 'Inventory Stock', to: '/dining/inventory', icon: 'package' },
            { label: 'Dining Menu', to: '/menu', icon: 'bookOpen' },
          ],
        },
      ],
      bottomTabs: [
        { label: 'Kitchen', to: '/staff/kitchen', icon: 'chefHat' },
        { label: 'Tables', to: '/dining/tables', icon: 'utensils' },
        { label: 'Delivery', to: '/staff/room-service', icon: 'bell' },
        { label: 'Stock', to: '/dining/inventory', icon: 'package' },
      ],
    };
  }

  if (r === 'spa') {
    return {
      sections: [
        {
          title: 'Spa & Wellness',
          items: [
            { label: 'Spa Desk & Bookings', to: '/wellness/spa', icon: 'sparkles' },
            { label: 'Propose Spa / Feature', to: '/staff/proposals', icon: 'plus' },
            { label: 'Guest Sanctuary Catalog', to: '/facilities', icon: 'calendar' },
            { label: 'My Profile', to: '/account', icon: 'user' },
          ],
        },
      ],
      bottomTabs: [
        { label: 'Spa Desk', to: '/wellness/spa', icon: 'sparkles' },
        { label: 'Propose', to: '/staff/proposals', icon: 'calendar' },
        { label: 'Alerts', to: '/notifications', icon: 'bell' },
        { label: 'Profile', to: '/account', icon: 'user' },
      ],
    };
  }

  if (['housekeeping', 'laundry', 'maintenance', 'concierge', 'bellhop', 'security', 'valet', 'accountant'].includes(r)) {
    const portalMap: Record<string, { title: string; home: string; icon: string }> = {
      housekeeping: { title: 'Housekeeping', home: '/staff/housekeeping', icon: 'brush' },
      laundry: { title: 'Laundry Ops', home: '/staff/laundry', icon: 'shirt' },
      maintenance: { title: 'Engineering', home: '/staff/maintenance', icon: 'wrench' },
      concierge: { title: 'Concierge', home: '/staff/concierge', icon: 'compass' },
      bellhop: { title: 'Bell Desk', home: '/staff/concierge', icon: 'compass' },
      security: { title: 'Security Ops', home: '/staff/security', icon: 'shieldAlert' },
      valet: { title: 'Valet & Gate', home: '/staff/security', icon: 'shieldAlert' },
      accountant: { title: 'Accounts', home: '/accounts/ledger', icon: 'creditCard' },
    };
    const info = portalMap[r] || portalMap.housekeeping;
    return {
      sections: [
        {
          title: info.title,
          items: [
            { label: `${info.title} Board`, to: info.home, icon: info.icon },
            { label: 'Housekeeping', to: '/staff/housekeeping', icon: 'brush' },
            { label: 'Laundry', to: '/staff/laundry', icon: 'shirt' },
            { label: 'Lost & Found', to: '/housekeeping/lost-found', icon: 'search' },
            { label: 'Linen Stock', to: '/housekeeping/linen', icon: 'package' },
            { label: 'Maintenance', to: '/staff/maintenance', icon: 'wrench' },
            { label: 'Preventive & Assets', to: '/maintenance/assets', icon: 'settings' },
            { label: 'Concierge Transfers', to: '/concierge/transfers', icon: 'compass' },
            { label: 'Security & Visitors', to: '/security/visitors', icon: 'shieldAlert' },
            { label: 'Accounts Ledger', to: '/accounts/ledger', icon: 'creditCard' },
            { label: 'Propose Feature / Room', to: '/staff/proposals', icon: 'sparkles' },
            { label: 'My Profile', to: '/account', icon: 'user' },
          ],
        },
      ],
      bottomTabs: [
        { label: 'Board', to: info.home, icon: info.icon },
        { label: 'Maint.', to: '/staff/maintenance', icon: 'wrench' },
        { label: 'Alerts', to: '/notifications', icon: 'bell' },
        { label: 'Profile', to: '/account', icon: 'user' },
      ],
    };
  }

  // Guest / Member
  return {
    sections: [
      {
        title: 'Guest Experience',
        items: [
          { label: 'My Stay Hub', to: '/dashboard', icon: 'home' },
          { label: 'Book a Suite', to: '/rooms', icon: 'bed' },
          { label: 'In-Room & Restaurant Dining', to: '/menu', icon: 'utensils' },
          { label: 'Spa & Facilities', to: '/facilities', icon: 'sparkles' },
          { label: 'My Bookings & Orders', to: '/my-bookings', icon: 'calendar' },
          { label: 'Concierge & Requests', to: '/concierge/request', icon: 'compass' },
          { label: 'Loyalty Rewards', to: '/crm/loyalty', icon: 'award' },
          { label: 'Reviews & Support', to: '/reviews', icon: 'star' },
          { label: 'My Account', to: '/account', icon: 'user' },
        ],
      },
    ],
    bottomTabs: [
      { label: 'Stay', to: '/dashboard', icon: 'home' },
      { label: 'Rooms', to: '/rooms', icon: 'bed' },
      { label: 'Dining', to: '/menu', icon: 'utensils' },
      { label: 'Bookings', to: '/my-bookings', icon: 'calendar' },
    ],
  };
}
