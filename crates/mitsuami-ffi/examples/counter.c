/* A window with a button that counts its clicks: mitsuami's C API, start to
   end. Its README shows this file. */
#include <mitsuami/mitsuami.h>
#include <stdio.h>

typedef struct App {
  MimiInstance instance;
  MimiNode label;
  unsigned clicks;
} App;

static void build(App* app) {
  MimiNode window, column, button;
  MimiWindowCreateInfo window_info = {
      .type = MIMI_TYPE_WINDOW_CREATE_INFO,
      .title = "Counter",
      .size = {320, 0},
      .sizing = MIMI_WINDOW_SIZING_FIT_CONTENT_HEIGHT,
  };
  mimiCreateWindow(app->instance, &window_info, &window);

  /* A column, laid out from the start: the layout is chained on. */
  MimiLayoutInfo layout = {
      .type = MIMI_TYPE_LAYOUT_INFO,
      .mask = MIMI_LAYOUT_GAP_BIT | MIMI_LAYOUT_PADDING_BIT,
      .gap = mimiLengthSpacing(MIMI_SPACING_MD),
      .padding = mimiEdgesAll(mimiLengthSpacing(MIMI_SPACING_LG)),
  };
  /* Each node is made in its parent, top-down. */
  MimiNodeCreateInfo column_info = {.type = MIMI_TYPE_NODE_CREATE_INFO,
                                    .next = &layout,
                                    .kind = MIMI_NODE_KIND_CONTAINER,
                                    .parent = window};
  mimiCreateNode(app->instance, &column_info, &column);

  MimiNodeCreateInfo label_info = {.type = MIMI_TYPE_NODE_CREATE_INFO,
                                   .kind = MIMI_NODE_KIND_TEXT,
                                   .parent = column,
                                   .text = "Not clicked yet"};
  mimiCreateNode(app->instance, &label_info, &app->label);

  /* Its events carry this, to tell it from other buttons. */
  MimiNodeCreateInfo button_info = {.type = MIMI_TYPE_NODE_CREATE_INFO,
                                    .kind = MIMI_NODE_KIND_BUTTON,
                                    .parent = column,
                                    .text = "Click me",
                                    .userData = "count"};
  mimiCreateNode(app->instance, &button_info, &button);
}

static void on_event(const MimiEventDataBaseHeader* event, void* userData) {
  App* app = userData;
  switch (event->type) {
    case MIMI_TYPE_EVENT_DATA_INSTANCE_READY:
      build(app);
      break;
    case MIMI_TYPE_EVENT_DATA_CLICKED: {
      char text[32];
      // snprintf is bounded; the analyzer asks for C11's snprintf_s, which is
      // optional, and glibc and macOS don't have it.
      // NOLINTNEXTLINE(clang-analyzer-security.insecureAPI.DeprecatedOrUnsafeBufferHandling)
      snprintf(text, sizeof text, "Clicked %u times", ++app->clicks);
      mimiSetTextProperty(app->label, MIMI_TEXT_PROPERTY_TEXT, text);
      break;
    }
    default:
      break;
  }
}

/* Why a call failed: the library says so here, while the call returns its
   code. */
static void on_message(MimiDebugMessageSeverityFlags severity,
                       const MimiDebugMessengerCallbackData* data,
                       void* userData) {
  (void)severity;
  (void)userData;
  fputs("mitsuami: ", stderr);
  fputs(data->functionName, stderr);
  fputs(": ", stderr);
  fputs(data->message, stderr);
  fputs("\n", stderr);
}

int main(void) {
  App app = {0};
  MimiDebugMessengerCreateInfo messenger = {
      .type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
      .pfnUserCallback = on_message,
  };
  MimiInstanceCreateInfo info = {
      .type = MIMI_TYPE_INSTANCE_CREATE_INFO,
      .next = &messenger,
      .applicationInfo = {.id = "com.example.Counter",
                          .name = "Counter",
                          .apiVersion = MIMI_CURRENT_API_VERSION},
      .pfnEventCallback = on_event,
      .userData = &app,
  };
  MimiResult result = mimiCreateInstance(&info, &app.instance);
  if (MIMI_SUCCEEDED(result)) result = mimiRunInstance(app.instance);
  mimiDestroyInstance(app.instance);
  if (MIMI_FAILED(result)) {
    char name[MIMI_MAX_RESULT_STRING_SIZE];
    mimiResultToString(result, name);
    fputs("mitsuami: ", stderr);
    fputs(name, stderr);
    fputs("\n", stderr);
    return 1;
  }
  return 0;
}
