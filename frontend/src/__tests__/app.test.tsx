import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from '../App';

describe('Seda Studio App', () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.lang = 'fa';
    document.documentElement.dir = 'rtl';
    document.documentElement.setAttribute('data-theme', 'dark');

    vi.stubGlobal(
      'fetch',
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.includes('/api/health')) {
          return new Response(
            JSON.stringify({
              status: 'ok',
              app: 'Seda Studio',
              ffmpeg: true,
              active_model: 'tiny',
              active_model_cached: true,
              provider: 'local',
            }),
            { status: 200 },
          );
        }
        if (url.includes('/api/sessions')) {
          return new Response(JSON.stringify([]), { status: 200 });
        }
        if (url.includes('/api/voiceprints')) {
          return new Response(JSON.stringify([]), { status: 200 });
        }
        if (url.includes('/api/settings')) {
          return new Response(
            JSON.stringify({
              ui_language: 'fa',
              theme: 'dark',
              whisper_model: 'tiny',
              default_language: 'auto',
              diarization_sensitivity: 0.5,
              max_speakers: 8,
              transcription_provider: 'local',
              external_api_url: '',
              external_api_key_set: false,
              external_api_model: 'whisper-1',
            }),
            { status: 200 },
          );
        }
        if (url.includes('/api/models')) {
          return new Response(
            JSON.stringify([
              {
                id: 'tiny',
                name: 'Tiny',
                size_mb: 75,
                speed: 'very_fast',
                accuracy: 'basic',
                description_fa: 'سریع',
                description_en: 'Fast',
                cached: true,
                active: true,
                download_status: 'ready',
              },
            ]),
            { status: 200 },
          );
        }
        return new Response(JSON.stringify({}), { status: 200 });
      }),
    );
  });

  it('renders Persian RTL dark studio by default', async () => {
    render(<App />);
    expect(document.documentElement.dir).toBe('rtl');
    expect(document.documentElement.lang).toBe('fa');
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
    expect(screen.getByText('شروع ضبط')).toBeInTheDocument();
    expect(screen.getByText('اجرای جلسه نمونه')).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByText('موتور راست و TinyASR آماده')).toBeInTheDocument();
    });
  });

  it('toggles language to English LTR and switches theme to light', () => {
    render(<App />);
    const langBtns = screen.getAllByRole('button', { name: 'Toggle language' });
    fireEvent.click(langBtns[0]);
    expect(document.documentElement.dir).toBe('ltr');
    expect(document.documentElement.lang).toBe('en');
    expect(screen.getByText('Start Recording')).toBeInTheDocument();

    const themeBtns = screen.getAllByRole('button', { name: 'Light Mode' });
    fireEvent.click(themeBtns[0]);
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
  });

  it('navigates between Library, Voiceprints, and Settings views', async () => {
    render(<App />);
    const libBtn = screen.getAllByRole('button', { name: 'آرشیو جلسات' })[0];
    fireEvent.click(libBtn);
    await waitFor(() => {
      expect(screen.getByText('آرشیو جلسات و کلاس‌ها')).toBeInTheDocument();
    });

    const vpBtn = screen.getAllByRole('button', { name: 'اثر صداها' })[0];
    fireEvent.click(vpBtn);
    await waitFor(() => {
      expect(screen.getByText('کتابخانه اثر صداها')).toBeInTheDocument();
    });

    const setBtn = screen.getAllByRole('button', { name: 'تنظیمات' })[0];
    fireEvent.click(setBtn);
    await waitFor(() => {
      expect(screen.getByText('تنظیمات برنامه و هوش مصنوعی')).toBeInTheDocument();
    });
  });
});
