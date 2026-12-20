import React from 'react';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { AuthProvider, useAuth } from './context/AuthContext';
import { CartProvider } from './context/CartContext';
import { ThemeProvider } from './context/ThemeContext';
import { ToastProvider } from './context/ToastContext';
import {
  AccountsLedgerPage, InvoicePrintPage, QrVerifyPage, RefundApprovalsPage, SettlementAndTaxPage,
} from './pages/AccountsPortals';
import {
  AdminAllBookingsPage, AdminAnalyticsPage, AdminCatalogProposalsPage, AdminFacilitiesCrudPage, AdminMenuCrudPage,
  AdminRoomsCrudPage, SuperAdminPortalExtras,
} from './pages/AdminCrudPortals';
import { ForgotPasswordPage, LoginPage, SignupPage, StaffInviteAcceptPage } from './pages/AuthPages';
import { FacilitiesPage, FacilityDetailPage, MenuPage, RoomDetailPage, RoomsPage } from './pages/CatalogPages';
import {
  AccountPage, BookingConfirmationPage, CartCheckoutPage, GuestConciergePage,
  GuestDashboardPage, GuestLoyaltyPage, GuestOrderTrackerPage, MyBookingsPage, ServiceRequestPage,
} from './pages/GuestPages';
import { LandingPage } from './pages/LandingPage';
import {
  AdminDashboardPage, AdminNewsletterPage, AdminStaffInvitePage, AdminStaffRosterPage,
  AuditLogPage, ManagerBroadcastsPage, ManagerCalendarPage, ManagerDashboardPage,
  ManagerReportsPage, ManagerShiftsExpensesPage, SuperAdminSettingsPage,
} from './pages/ManagementPortals';
import { PayOtpPage, PayQrPage } from './pages/PaymentPages';
import { BanquetsPage, NotificationsPage, ReviewsPage, SearchPage, SupportPage } from './pages/PublicExtraPages';
import {
  ConciergeTransfersPage, EmergencyBoardPage, EventsHubPage, KitchenInventoryPage,
  KitchenMenuAvailabilityPage, LaundryPortal, LinenTrackerPortal, LostFoundPortal,
  MaintenanceExtrasPage, RoomServiceQueuePage, SecurityExtrasPage,
} from './pages/StaffOpsPortals';
import {
  ConciergeStaffPortal, DiningTablesPortal, FrontDeskPortal, HousekeepingPortal,
  KitchenPortal, MaintenancePortal, NightAuditPage, SecurityPortal, SimpleStaffListPortal, SpaStaffPortal, StaffProposalsPage, WalkInPage,
} from './pages/StaffPortals';

const ProtectedRoute: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { loading, authenticated } = useAuth();
  if (loading) return <div style={{ padding: 32 }}>Loading Nur-e-Haya OS...</div>;
  if (!authenticated) return <Navigate to="/login" replace />;
  return <>{children}</>;
};

export const AppRoutes: React.FC = () => (
  <Routes>
    {/* Public Landing & Catalog */}
    <Route path="/" element={<LandingPage />} />
    <Route path="/landing" element={<LandingPage />} />
    <Route path="/rooms" element={<RoomsPage />} />
    <Route path="/rooms/:id" element={<RoomDetailPage />} />
    <Route path="/menu" element={<MenuPage initialCategory="all" />} />
    <Route path="/menu/foods" element={<MenuPage initialCategory="foods" />} />
    <Route path="/menu/drinks" element={<MenuPage initialCategory="drinks" />} />
    <Route path="/menu/snacks" element={<MenuPage initialCategory="snacks" />} />
    <Route path="/facilities" element={<FacilitiesPage />} />
    <Route path="/facilities/:id" element={<FacilityDetailPage />} />
    <Route path="/events/banquets" element={<BanquetsPage />} />
    <Route path="/reviews" element={<ReviewsPage />} />
    <Route path="/help" element={<SupportPage />} />
    <Route path="/support" element={<SupportPage />} />
    <Route path="/security/emergency" element={<EmergencyBoardPage />} />

    {/* Auth */}
    <Route path="/login" element={<LoginPage />} />
    <Route path="/signup" element={<SignupPage />} />
    <Route path="/register" element={<SignupPage />} />
    <Route path="/forgot-password" element={<ForgotPasswordPage />} />
    <Route path="/reset-password" element={<ForgotPasswordPage />} />
    <Route path="/reset-password/:token" element={<ForgotPasswordPage />} />
    <Route path="/invite/:token" element={<StaffInviteAcceptPage />} />

    {/* Guest & Payments */}
    <Route path="/dashboard" element={<ProtectedRoute><GuestDashboardPage /></ProtectedRoute>} />
    <Route path="/cart" element={<CartCheckoutPage />} />
    <Route path="/checkout" element={<CartCheckoutPage />} />
    <Route path="/confirmation/:id" element={<ProtectedRoute><BookingConfirmationPage /></ProtectedRoute>} />
    <Route path="/my-bookings" element={<ProtectedRoute><MyBookingsPage /></ProtectedRoute>} />
    <Route path="/bookings/:id" element={<ProtectedRoute><BookingConfirmationPage /></ProtectedRoute>} />
    <Route path="/pay/:txnId/otp" element={<ProtectedRoute><PayOtpPage /></ProtectedRoute>} />
    <Route path="/pay/:txnId" element={<ProtectedRoute><PayQrPage /></ProtectedRoute>} />
    <Route path="/dining/order/:orderRef" element={<ProtectedRoute><GuestOrderTrackerPage /></ProtectedRoute>} />
    <Route path="/concierge/request" element={<ProtectedRoute><GuestConciergePage /></ProtectedRoute>} />
    <Route path="/services/request" element={<ProtectedRoute><ServiceRequestPage /></ProtectedRoute>} />
    <Route path="/crm/loyalty" element={<ProtectedRoute><GuestLoyaltyPage /></ProtectedRoute>} />
    <Route path="/account" element={<ProtectedRoute><AccountPage /></ProtectedRoute>} />
    <Route path="/profile" element={<ProtectedRoute><AccountPage /></ProtectedRoute>} />
    <Route path="/notifications" element={<ProtectedRoute><NotificationsPage /></ProtectedRoute>} />
    <Route path="/search" element={<ProtectedRoute><SearchPage /></ProtectedRoute>} />

    {/* Staff Department Portals */}
    <Route path="/staff/front-desk" element={<ProtectedRoute><FrontDeskPortal /></ProtectedRoute>} />
    <Route path="/frontdesk" element={<ProtectedRoute><FrontDeskPortal /></ProtectedRoute>} />
    <Route path="/frontdesk/walkin" element={<ProtectedRoute><WalkInPage /></ProtectedRoute>} />
    <Route path="/frontdesk/guests" element={<ProtectedRoute><SimpleStaffListPortal title="Guest Directory" endpoint="/api/front-desk/guests" /></ProtectedRoute>} />
    <Route path="/frontdesk/night-audit" element={<ProtectedRoute><NightAuditPage /></ProtectedRoute>} />

    <Route path="/staff/kitchen" element={<ProtectedRoute><KitchenPortal /></ProtectedRoute>} />
    <Route path="/dining/kitchen" element={<ProtectedRoute><KitchenPortal /></ProtectedRoute>} />
    <Route path="/staff/kitchen/menu" element={<ProtectedRoute><KitchenMenuAvailabilityPage /></ProtectedRoute>} />
    <Route path="/dining/tables" element={<ProtectedRoute><DiningTablesPortal /></ProtectedRoute>} />
    <Route path="/staff/waiter" element={<ProtectedRoute><DiningTablesPortal /></ProtectedRoute>} />
    <Route path="/staff/room-service" element={<ProtectedRoute><RoomServiceQueuePage /></ProtectedRoute>} />
    <Route path="/dining/inventory" element={<ProtectedRoute><KitchenInventoryPage /></ProtectedRoute>} />

    <Route path="/staff/housekeeping" element={<ProtectedRoute><HousekeepingPortal /></ProtectedRoute>} />
    <Route path="/housekeeping/lost-found" element={<ProtectedRoute><LostFoundPortal /></ProtectedRoute>} />
    <Route path="/housekeeping/linen" element={<ProtectedRoute><LinenTrackerPortal /></ProtectedRoute>} />
    <Route path="/staff/laundry" element={<ProtectedRoute><LaundryPortal /></ProtectedRoute>} />

    <Route path="/staff/maintenance" element={<ProtectedRoute><MaintenancePortal /></ProtectedRoute>} />
    <Route path="/maintenance/preventive" element={<ProtectedRoute><MaintenanceExtrasPage /></ProtectedRoute>} />
    <Route path="/maintenance/assets" element={<ProtectedRoute><MaintenanceExtrasPage /></ProtectedRoute>} />

    <Route path="/staff/concierge" element={<ProtectedRoute><ConciergeStaffPortal /></ProtectedRoute>} />
    <Route path="/concierge/transfers" element={<ProtectedRoute><ConciergeTransfersPage /></ProtectedRoute>} />
    <Route path="/wellness/spa" element={<ProtectedRoute><SpaStaffPortal /></ProtectedRoute>} />
    <Route path="/staff/spa" element={<ProtectedRoute><SpaStaffPortal /></ProtectedRoute>} />
    <Route path="/staff/proposals" element={<ProtectedRoute><StaffProposalsPage /></ProtectedRoute>} />

    <Route path="/staff/security" element={<ProtectedRoute><SecurityPortal /></ProtectedRoute>} />
    <Route path="/staff/security/flags" element={<ProtectedRoute><SecurityExtrasPage /></ProtectedRoute>} />
    <Route path="/security/visitors" element={<ProtectedRoute><SecurityExtrasPage /></ProtectedRoute>} />
    <Route path="/security/parking" element={<ProtectedRoute><SecurityExtrasPage /></ProtectedRoute>} />

    <Route path="/events/calendar" element={<ProtectedRoute><EventsHubPage /></ProtectedRoute>} />
    <Route path="/events/enquiries" element={<ProtectedRoute><EventsHubPage /></ProtectedRoute>} />

    {/* Accounts */}
    <Route path="/accounts" element={<ProtectedRoute><AccountsLedgerPage /></ProtectedRoute>} />
    <Route path="/accounts/ledger" element={<ProtectedRoute><AccountsLedgerPage /></ProtectedRoute>} />
    <Route path="/accounts/invoices/:bookingId" element={<ProtectedRoute><InvoicePrintPage /></ProtectedRoute>} />
    <Route path="/accounts/qr-verify" element={<ProtectedRoute><QrVerifyPage /></ProtectedRoute>} />
    <Route path="/accounts/settlement" element={<ProtectedRoute><SettlementAndTaxPage mode="settlement" /></ProtectedRoute>} />
    <Route path="/accounts/taxes" element={<ProtectedRoute><SettlementAndTaxPage mode="taxes" /></ProtectedRoute>} />

    {/* Manager, Admin & Super Admin */}
    <Route path="/manager" element={<ProtectedRoute><ManagerDashboardPage /></ProtectedRoute>} />
    <Route path="/manager/calendar" element={<ProtectedRoute><ManagerCalendarPage /></ProtectedRoute>} />
    <Route path="/manager/announcements" element={<ProtectedRoute><ManagerBroadcastsPage /></ProtectedRoute>} />
    <Route path="/manager/reports" element={<ProtectedRoute><ManagerReportsPage /></ProtectedRoute>} />
    <Route path="/manager/shifts" element={<ProtectedRoute><ManagerShiftsExpensesPage /></ProtectedRoute>} />
    <Route path="/manager/expenses" element={<ProtectedRoute><ManagerShiftsExpensesPage /></ProtectedRoute>} />

    <Route path="/admin" element={<ProtectedRoute><AdminDashboardPage /></ProtectedRoute>} />
    <Route path="/admin/analytics" element={<ProtectedRoute><AdminAnalyticsPage /></ProtectedRoute>} />
    <Route path="/admin/staff" element={<ProtectedRoute><AdminStaffRosterPage /></ProtectedRoute>} />
    <Route path="/admin/staff/invite" element={<ProtectedRoute><AdminStaffInvitePage /></ProtectedRoute>} />
    <Route path="/admin/rooms" element={<ProtectedRoute><AdminRoomsCrudPage /></ProtectedRoute>} />
    <Route path="/admin/menu" element={<ProtectedRoute><AdminMenuCrudPage /></ProtectedRoute>} />
    <Route path="/admin/facilities" element={<ProtectedRoute><AdminFacilitiesCrudPage /></ProtectedRoute>} />
    <Route path="/admin/proposals" element={<ProtectedRoute><AdminCatalogProposalsPage /></ProtectedRoute>} />
    <Route path="/admin/promo-codes" element={<ProtectedRoute><AdminFacilitiesCrudPage /></ProtectedRoute>} />
    <Route path="/admin/bookings" element={<ProtectedRoute><AdminAllBookingsPage /></ProtectedRoute>} />
    <Route path="/admin/incidents" element={<ProtectedRoute><SimpleStaffListPortal title="Incidents Executive Rollup" endpoint="/api/admin/incidents" /></ProtectedRoute>} />
    <Route path="/admin/refunds" element={<ProtectedRoute><RefundApprovalsPage /></ProtectedRoute>} />
    <Route path="/admin/newsletter" element={<ProtectedRoute><AdminNewsletterPage /></ProtectedRoute>} />

    <Route path="/super-admin" element={<ProtectedRoute><SuperAdminSettingsPage /></ProtectedRoute>} />
    <Route path="/super-admin/audit-log" element={<ProtectedRoute><AuditLogPage /></ProtectedRoute>} />
    <Route path="/super-admin/settings" element={<ProtectedRoute><SuperAdminSettingsPage /></ProtectedRoute>} />
    <Route path="/super-admin/admins" element={<ProtectedRoute><SuperAdminPortalExtras /></ProtectedRoute>} />
    <Route path="/super-admin/properties" element={<ProtectedRoute><SuperAdminPortalExtras /></ProtectedRoute>} />
    <Route path="/super-admin/impersonate" element={<ProtectedRoute><SuperAdminPortalExtras /></ProtectedRoute>} />

    <Route path="*" element={<Navigate to="/" replace />} />
  </Routes>
);

export const App: React.FC = () => (
  <ThemeProvider>
    <ToastProvider>
      <AuthProvider>
        <CartProvider>
          <BrowserRouter>
            <AppRoutes />
          </BrowserRouter>
        </CartProvider>
      </AuthProvider>
    </ToastProvider>
  </ThemeProvider>
);

export default App;
