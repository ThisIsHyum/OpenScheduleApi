package server

import (
	"errors"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/dto"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/repository"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/service"
	"github.com/gofiber/fiber/v3"
	"github.com/sirupsen/logrus"
)

const (
	getColleges        = "/colleges"
	getCollege         = "/colleges/:id"
	getCollegeLastDate = "/colleges/:id/schedules/last"
)

type CollegeHandler struct {
	service *service.CollegeService
	logger  *logrus.Logger
}

func NewCollegeHandler(app *fiber.App, repos repository.Repos, logger *logrus.Logger) {
	collegeService := service.NewCollegeService(repos.CollegeRepo, repos.CampusRepo)
	handler := CollegeHandler{service: collegeService, logger: logger}
	app.Get(getColleges, handler.GetColleges)
	app.Get(getCollege, handler.GetCollege)
	app.Get(getCollegeLastDate, handler.GetLastDate)
}

// @Summary get colleges
// @Description get all colleges or a college with specified name
// @Tags colleges
// @Produce json
// @Param name query string false "College name"
// @Success 200 {array}  dto.CollegeResponse
// @Failure 500 {object} dto.ErrorResponse
// @Router /colleges [get]
func (h CollegeHandler) GetColleges(ctx fiber.Ctx) error {
	c := ctx.Context()
	name := ctx.Query("name")
	colleges, err := h.service.GetColleges(c, name)
	if err != nil {
		h.logger.WithField("error", err).Error("unable to get colleges")
		return dto.NewErrorResponse("internal server error", fiber.StatusInternalServerError).Send(ctx)
	}
	return ctx.JSON(colleges)
}

// @Summary get a college by ID
// @Description get a single college by its ID
// @Tags colleges
// @Produce json
// @Param id path int true "College ID"
// @Success 200 {object} dto.CollegeResponse
// @Failure 400 {object} dto.ErrorResponse
// @Failure 404 {object} dto.ErrorResponse
// @Failure 500 {object} dto.ErrorResponse
// @Router /colleges/{id} [get]
func (h CollegeHandler) GetCollege(ctx fiber.Ctx) error {
	c := ctx.Context()
	id := fiber.Params[uint](ctx, "id")
	if id == 0 {
		return dto.NewErrorResponse("invalid id", fiber.StatusBadRequest).Send(ctx)
	}

	college, err := h.service.GetCollege(c, id)
	if errors.Is(err, domain.ErrNotFound) {
		return dto.NewErrorResponse("college not found", fiber.StatusNotFound).Send(ctx)
	} else if err != nil {
		h.logger.WithField("error", err).Error("unable to get college")
		return dto.NewErrorResponse("internal server error", fiber.StatusInternalServerError).Send(ctx)
	}
	return ctx.JSON(college)
}

// @Summary get last lesson date
// @Description get the last lesson date by college ID
// @Tags colleges
// @Produce json
// @Param id path int true "College ID"
// @Success 200 {object} dto.DateResponse
// @Failure 400 {object} dto.ErrorResponse
// @Failure 404 {object} dto.ErrorResponse
// @Failure 500 {object} dto.ErrorResponse
// @Router /colleges/{id}/schedules/last [get]
func (h CollegeHandler) GetLastDate(ctx fiber.Ctx) error {
	c := ctx.Context()

	id := fiber.Params[uint](ctx, "id")
	if id == 0 {
		return dto.NewErrorResponse("invalid id", fiber.StatusBadRequest).Send(ctx)
	}
	date, err := h.service.GetLastDate(c, id)
	if errors.Is(err, domain.ErrNotFound) {
		return dto.NewErrorResponse("date not found", fiber.StatusNotFound).Send(ctx)
	} else if err != nil {
		return dto.NewErrorResponse("internal server error", fiber.StatusInternalServerError).Send(ctx)
	}
	return ctx.JSON(dto.DateResponse{Date: *date})
}
