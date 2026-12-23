package routes

import (
	g "github.com/gin-gonic/gin"
	"net/http"
	"net/http/httptest"
	"testing"
)

func Show(c *g.Context)       { c.String(http.StatusOK, c.Param("id")) }
func Middleware(c *g.Context) { c.Header("X-Probe", "yes"); c.Next() }
func Save(c *g.Context)       { c.Status(http.StatusAccepted) }

type Local struct{}

func (Local) GET(_ string, _ g.HandlerFunc) {}
func TestCodeweaveGin(t *testing.T) {
	g.SetMode(g.TestMode)
	r := g.New()
	v := r.Group("/v1", Middleware)
	users := v.Group("/users")
	users.GET("/:id", Show)
	r.Handle("POST", "/save", Save)
	r.GET("/inline", func(c *g.Context) { c.Status(204) })
	local := Local{}
	local.GET("/fake", Show)
	got := map[string]bool{}
	for _, route := range r.Routes() {
		got[route.Method+" "+route.Path] = true
	}
	for _, name := range []string{"GET /v1/users/:id", "POST /save", "GET /inline"} {
		if !got[name] {
			t.Fatal(name)
		}
	}
	if len(got) != 3 || got["GET /fake"] {
		t.Fatal(got)
	}
	w := httptest.NewRecorder()
	r.ServeHTTP(w, httptest.NewRequest("GET", "/v1/users/4", nil))
	if w.Code != 200 || w.Body.String() != "4" || w.Header().Get("X-Probe") != "yes" {
		t.Fatal(w.Code, w.Body.String())
	}
	t.Run("shadow", func(t *testing.T) { var r = Local{}; r.GET("/wrong", Show) })
	t.Run("inline", func(t *testing.T) {
		w := httptest.NewRecorder()
		r.ServeHTTP(w, httptest.NewRequest("GET", "/inline", nil))
		if w.Code != 204 {
			t.Fatal(w.Code)
		}
	})
	t.Run("zeroEngine", func(t *testing.T) {
		defer func() {
			if recover() == nil {
				t.Fatal("uninitialized canonical Engine registered a route")
			}
		}()
		e := &g.Engine{}
		e.GET("/cannot-register", Show)
	})
}
