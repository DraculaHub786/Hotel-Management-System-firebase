import React, { useEffect, useRef, useState } from 'react';
import { Headphones, MessageCircle, RotateCcw, Send, Sparkles, X } from 'lucide-react';
import { apiRequest } from '../lib/api';

interface ChatMsg {
  from: 'user' | 'bot';
  text: string;
  suggestions?: string[];
  failedQuery?: string;
  suggestTransfer?: boolean;
}

function cleanDisplayText(raw: string): string {
  return raw.replace(/\*\*/g, '').replace(/\*/g, '');
}

const WELCOME_MSG: ChatMsg = {
  from: 'bot',
  text: "Namaste! I'm your 24/7 Nur-e-Haya Digital Concierge. Ask about suites, specific dishes, spa slots, or check-in timings.",
  suggestions: [
    'What are your Spa treatments and rates?',
    'What are check-in and check-out times?',
    'Tell me about room rates',
  ],
};

export const ChatbotWidget: React.FC = () => {
  const [open, setOpen] = useState(false);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [escalated, setEscalated] = useState(false);
  const [messages, setMessages] = useState<ChatMsg[]>([WELCOME_MSG]);
  const historyLoadedRef = useRef(false);
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    endRef.current?.scrollIntoView?.({ behavior: 'smooth' });
    if (historyLoadedRef.current) return;
    historyLoadedRef.current = true;
    apiRequest<any>('/api/chatbot/history')
      .then((res) => {
        const list = res?.history || [];
        if (Array.isArray(list) && list.length > 0) {
          const restored: ChatMsg[] = [WELCOME_MSG];
          for (const h of list) {
            if (h.user_message) restored.push({ from: 'user', text: h.user_message });
            if (h.bot_response) restored.push({ from: 'bot', text: h.bot_response });
          }
          setMessages(restored);
        }
      })
      .catch(() => {});
  }, [open]);

  useEffect(() => {
    if (open) endRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, open, sending]);

  const sendText = async (txt: string, skipUserEcho = false) => {
    const clean = txt.trim();
    if (!clean || sending) return;
    if (!skipUserEcho) {
      setMessages((m) => [...m, { from: 'user', text: clean }]);
      setInput('');
    }
    setSending(true);
    try {
      const res = await apiRequest<any>('/api/chatbot/message', {
        method: 'POST',
        body: { message: clean },
      });
      setMessages((m) => [
        ...m,
        {
          from: 'bot',
          text: res.response || 'Here to assist you.',
          suggestions: res.suggestions || [],
          suggestTransfer: Boolean(res.suggest_transfer),
        },
      ]);
    } catch (err: any) {
      setMessages((m) => [
        ...m,
        {
          from: 'bot',
          text: err?.message
            ? `Concierge service couldn't reply (${err.message}). Make sure the backend is running on port 5000 and retry.`
            : "Concierge service is currently unreachable. Ensure the backend server is running and tap Retry.",
          failedQuery: clean,
        },
      ]);
    } finally {
      setSending(false);
    }
  };

  const requestHuman = async () => {
    if (escalated) return;
    try {
      const lastUser = [...messages].reverse().find((m) => m.from === 'user')?.text || 'Guest requested live concierge assistance';
      const res = await apiRequest<any>('/api/chatbot/transfer', {
        method: 'POST',
        body: { reason: lastUser },
      });
      setEscalated(true);
      setMessages((m) => [
        ...m,
        {
          from: 'bot',
          text: res?.message || 'Transfer request submitted to our live concierge team (+91 80105 72845).',
        },
      ]);
    } catch {
      setMessages((m) => [
        ...m,
        {
          from: 'bot',
          text: 'Direct Front Desk line: +91 80105 72845.',
        },
      ]);
    }
  };

  return (
    <>
      {open && (
        <div className="chatbot-window" role="dialog" aria-label="Nur-e-Haya Concierge Chat">
          <div style={{ padding: '12px 14px', background: 'var(--teal)', color: 'var(--teal-ink)', display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <Sparkles size={18} />
              <div>
                <div style={{ fontWeight: 700, fontSize: '0.95rem' }}>Nur-e-Haya Concierge</div>
                <div style={{ fontSize: '0.72rem', opacity: 0.85 }}>Instant 24/7 assistant</div>
              </div>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
              <button
                type="button"
                onClick={requestHuman}
                disabled={escalated}
                title="Escalate to live concierge staff"
                aria-label="Talk to human concierge"
                style={{
                  background: 'rgba(21,15,12,0.18)',
                  border: 'none',
                  color: 'inherit',
                  cursor: escalated ? 'default' : 'pointer',
                  padding: '5px 8px',
                  borderRadius: 999,
                  fontSize: '0.72rem',
                  fontWeight: 600,
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 4,
                }}
              >
                <Headphones size={13} />
                {escalated ? 'Requested' : 'Human'}
              </button>
              <button
                type="button"
                onClick={() => setOpen(false)}
                aria-label="Close concierge chat"
                style={{ background: 'none', border: 'none', color: 'inherit', cursor: 'pointer', padding: 6 }}
              >
                <X size={18} />
              </button>
            </div>
          </div>

          <div style={{ flex: 1, overflowY: 'auto', padding: 12, display: 'flex', flexDirection: 'column', gap: 10 }}>
            {messages.map((m, idx) => (
              <div key={idx} style={{ alignSelf: m.from === 'user' ? 'flex-end' : 'flex-start', maxWidth: '88%' }}>
                <div
                  style={{
                    padding: '9px 12px',
                    borderRadius: 12,
                    background: m.from === 'user' ? 'var(--teal)' : 'var(--surface-2)',
                    color: m.from === 'user' ? 'var(--teal-ink)' : 'var(--text)',
                    fontSize: '0.86rem',
                    whiteSpace: 'pre-line',
                  }}
                >
                  {cleanDisplayText(m.text)}
                </div>

                {m.failedQuery && (
                  <button
                    type="button"
                    onClick={() => sendText(m.failedQuery!, true)}
                    style={{
                      marginTop: 6,
                      padding: '5px 10px',
                      borderRadius: 999,
                      border: '1px solid var(--border-strong)',
                      background: 'var(--surface)',
                      color: 'var(--teal)',
                      fontSize: '0.76rem',
                      fontWeight: 600,
                      cursor: 'pointer',
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 4,
                    }}
                  >
                    <RotateCcw size={12} /> Retry
                  </button>
                )}

                {m.suggestTransfer && !escalated && (
                  <button
                    type="button"
                    onClick={requestHuman}
                    style={{
                      marginTop: 6,
                      marginRight: 6,
                      padding: '5px 10px',
                      borderRadius: 999,
                      border: 'none',
                      background: 'var(--teal)',
                      color: 'var(--teal-ink)',
                      fontSize: '0.76rem',
                      fontWeight: 600,
                      cursor: 'pointer',
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 4,
                    }}
                  >
                    <Headphones size={12} /> Escalate to Human
                  </button>
                )}

                {m.suggestions && m.suggestions.length > 0 && idx === messages.length - 1 && (
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginTop: 8 }}>
                    {m.suggestions.slice(0, 3).map((s) => (
                      <button
                        key={s}
                        type="button"
                        onClick={() => sendText(s)}
                        style={{
                          padding: '5px 10px',
                          borderRadius: 999,
                          border: '1px solid var(--border-strong)',
                          background: 'var(--surface)',
                          color: 'var(--teal)',
                          fontSize: '0.75rem',
                          cursor: 'pointer',
                        }}
                      >
                        {s}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            ))}
            {sending && (
              <div style={{ alignSelf: 'flex-start', padding: '7px 12px', borderRadius: 12, background: 'var(--surface-2)', color: 'var(--text-3)', fontSize: '0.82rem' }}>
                Concierge is replying...
              </div>
            )}
            <div ref={endRef} />
          </div>

          <form
            onSubmit={(e) => {
              e.preventDefault();
              sendText(input);
            }}
            style={{ padding: 10, borderTop: '1px solid var(--border)', display: 'flex', gap: 8 }}
          >
            <input
              className="input"
              placeholder="Ask concierge..."
              value={input}
              onChange={(e) => setInput(e.target.value)}
              style={{ minHeight: 40, flex: 1 }}
            />
            <button type="submit" className="btn btn-primary" disabled={sending} style={{ minHeight: 40, padding: '0 12px' }} aria-label="Send message">
              <Send size={16} />
            </button>
          </form>
        </div>
      )}

      <button
        type="button"
        className="chatbot-fab"
        onClick={() => setOpen((o) => !o)}
        aria-label="Toggle Concierge Assistant"
      >
        {open ? <X size={22} /> : <MessageCircle size={22} />}
      </button>
    </>
  );
};
